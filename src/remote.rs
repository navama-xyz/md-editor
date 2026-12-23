//! Remote images (FR-25, FR-26): downloaded on background threads and kept in
//! a disk cache, so the UI never waits on the network.
//!
//! Workers are plain threads with small stacks. They start only when an image
//! has to be downloaded (at most `MAX_WORKERS`) and exit after `IDLE` without work.

use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, SystemTime};

use eframe::egui;

const MAX_WORKERS: usize = 4;
const IDLE: Duration = Duration::from_secs(30);
const STACK: usize = 256 * 1024;
const TIMEOUT: Duration = Duration::from_secs(15);
const MAX_REDIRECTS: u32 = 5;
const MAX_BYTES: u64 = 20 * 1024 * 1024;
const CACHE_LIMIT: u64 = 200 * 1024 * 1024;
/// Extensions of the image types the preview can draw.
const EXTS: [&str; 4] = ["png", "jpg", "gif", "webp"];

/// Where a remote image stands.
#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Loading,
    /// Downloaded; the cached file to draw.
    Ready(PathBuf),
    /// Why it can't be shown.
    Failed(String),
}

/// True for the URLs this module downloads.
pub fn is_remote(url: &str) -> bool {
    let lower = url.get(..8).unwrap_or(url).to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

pub struct RemoteImages {
    shared: Arc<Shared>,
    /// `None` when no cache folder can be found (no `$HOME`).
    dir: Option<PathBuf>,
}

struct Shared {
    inner: Mutex<Inner>,
    wake: Condvar,
}

#[derive(Default)]
struct Inner {
    images: HashMap<String, Status>,
    queue: VecDeque<String>,
    workers: usize,
    idle: usize,
    ctx: Option<egui::Context>,
    agent: Option<ureq::Agent>,
}

impl Default for RemoteImages {
    fn default() -> Self {
        Self::with_dir(cache_dir())
    }
}

impl RemoteImages {
    fn with_dir(dir: Option<PathBuf>) -> Self {
        let shared = Arc::new(Shared { inner: Mutex::default(), wake: Condvar::new() });
        Self { shared, dir }
    }

    /// The image's status; starts a download the first time a URL is seen.
    pub fn get(&self, url: &str, ctx: &egui::Context) -> Status {
        let mut inner = self.shared.lock();
        if let Some(status) = inner.images.get(url) {
            return status.clone();
        }
        let Some(dir) = &self.dir else {
            return Status::Failed("No cache folder".into());
        };
        if let Some(path) = find_cached(dir, url) {
            touch(&path);
            let status = Status::Ready(path);
            inner.images.insert(url.to_owned(), status.clone());
            return status;
        }
        inner.images.insert(url.to_owned(), Status::Loading);
        inner.queue.push_back(url.to_owned());
        inner.ctx.get_or_insert_with(|| ctx.clone());
        if inner.idle == 0 && inner.workers < MAX_WORKERS {
            let agent = inner.agent.get_or_insert_with(agent).clone();
            let spawned = thread::Builder::new()
                .name("image-download".into())
                .stack_size(STACK)
                .spawn({
                    let shared = self.shared.clone();
                    let dir = dir.clone();
                    move || worker(shared, dir, agent)
                });
            match spawned {
                Ok(_) => inner.workers += 1,
                Err(e) if inner.workers == 0 => {
                    inner.queue.clear();
                    let status = Status::Failed(format!("Can't start download: {e}"));
                    inner.images.insert(url.to_owned(), status.clone());
                    return status;
                }
                // The running workers will get to it.
                Err(_) => {}
            }
        } else {
            self.shared.wake.notify_one();
        }
        Status::Loading
    }

    /// Lets failed images be tried again (called when a file is opened).
    pub fn forget_failures(&self) {
        self.shared.lock().images.retain(|_, s| !matches!(s, Status::Failed(_)));
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }
}

// ring has no post-quantum key exchange, which image downloads don't need;
// aws-lc-rs (which has it) needs cmake and a bigger C build.
#[allow(deprecated)]
fn agent() -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .max_redirects(MAX_REDIRECTS)
        .user_agent(format!("md-editor/{}", crate::version::version()))
        .tls_config(
            TlsConfig::builder()
                // rustls is built into the binary, so it runs on systems with
                // any OpenSSL version (D-044); certificates still come from
                // the system's store (/etc/pki on Red Hat systems).
                .provider(TlsProvider::Rustls)
                .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .new_agent()
}

fn worker(shared: Arc<Shared>, dir: PathBuf, agent: ureq::Agent) {
    loop {
        let url = {
            let mut inner = shared.lock();
            loop {
                if let Some(url) = inner.queue.pop_front() {
                    break url;
                }
                inner.idle += 1;
                let (next, wait) = shared.wake.wait_timeout(inner, IDLE).unwrap_or_else(|e| e.into_inner());
                inner = next;
                inner.idle -= 1;
                if wait.timed_out() && inner.queue.is_empty() {
                    inner.workers -= 1;
                    return;
                }
            }
        };
        let status = match download(&agent, &url).and_then(|bytes| store(&dir, &url, &bytes)) {
            Ok(path) => Status::Ready(path),
            Err(reason) => Status::Failed(reason),
        };
        let ctx = {
            let mut inner = shared.lock();
            inner.images.insert(url, status);
            inner.ctx.clone()
        };
        if let Some(ctx) = ctx {
            ctx.request_repaint();
        }
    }
}

fn download(agent: &ureq::Agent, url: &str) -> Result<Vec<u8>, String> {
    let describe = |e: ureq::Error| match e {
        ureq::Error::StatusCode(code) => format!("HTTP {code}"),
        ureq::Error::Timeout(_) => "Timed out".into(),
        ureq::Error::BodyExceedsLimit(_) => format!("Larger than {} MB", MAX_BYTES / 1024 / 1024),
        ureq::Error::TooManyRedirects => "Too many redirects".into(),
        other => other.to_string(),
    };
    let mut response = agent.get(url).call().map_err(describe)?;
    response.body_mut().with_config().limit(MAX_BYTES).read_to_vec().map_err(describe)
}

/// Saves a download in the cache under its URL hash and returns the path.
fn store(dir: &Path, url: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    let ext = match image::guess_format(bytes) {
        Ok(image::ImageFormat::Png) => "png",
        Ok(image::ImageFormat::Jpeg) => "jpg",
        Ok(image::ImageFormat::Gif) => "gif",
        Ok(image::ImageFormat::WebP) => "webp",
        _ => return Err("Can't show this image type".into()),
    };
    let fail = |e: std::io::Error| format!("Can't write cache: {e}");
    fs::create_dir_all(dir).map_err(fail)?;
    let name = cache_name(url);
    let path = dir.join(format!("{name}.{ext}"));
    let temp = dir.join(format!(".{name}.{:?}.tmp", thread::current().id()));
    fs::write(&temp, bytes).and_then(|_| fs::rename(&temp, &path)).map_err(|e| {
        let _ = fs::remove_file(&temp);
        fail(e)
    })?;
    evict(dir, CACHE_LIMIT, &path);
    Ok(path)
}

fn find_cached(dir: &Path, url: &str) -> Option<PathBuf> {
    let name = cache_name(url);
    EXTS.iter().map(|ext| dir.join(format!("{name}.{ext}"))).find(|p| p.is_file())
}

/// Marks a cached file as recently used.
fn touch(path: &Path) {
    if let Ok(file) = fs::File::options().write(true).open(path) {
        let _ = file.set_modified(SystemTime::now());
    }
}

/// Deletes the least recently used files until the cache fits in `limit`.
/// `keep` (the file just stored) is never deleted.
fn evict(dir: &Path, limit: u64, keep: &Path) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut files: Vec<(SystemTime, u64, PathBuf)> = entries
        .flatten()
        .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
        .filter_map(|e| {
            let meta = e.metadata().ok().filter(|m| m.is_file())?;
            Some((meta.modified().unwrap_or(SystemTime::UNIX_EPOCH), meta.len(), e.path()))
        })
        .collect();
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    files.sort();
    for (_, len, path) in files {
        if total <= limit {
            break;
        }
        if path != keep && fs::remove_file(&path).is_ok() {
            total -= len;
        }
    }
}

/// A stable file name for a URL: its 128-bit FNV-1a hash in hex.
fn cache_name(url: &str) -> String {
    let mut hash: u128 = 0x6c62272e07bb014262b821756295c58d;
    for &b in url.as_bytes() {
        hash ^= b as u128;
        hash = hash.wrapping_mul(0x0000000001000000000000000000013b);
    }
    format!("{hash:032x}")
}

/// `$XDG_CACHE_HOME/md-editor/images`, or `~/.cache/md-editor/images`.
fn cache_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))?;
    Some(base.join("md-editor").join("images"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// Serves `/ok.png` (a real PNG), `/text` (not an image) and 404 for the rest.
    fn serve() -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let png = fs::read("design/main-window.png").unwrap();
        thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut buf = [0; 1024];
                let n = stream.read(&mut buf).unwrap_or(0);
                let request = String::from_utf8_lossy(&buf[..n]);
                let path = request.split_whitespace().nth(1).unwrap_or("").to_owned();
                let (status, body): (&str, &[u8]) = match path.as_str() {
                    "/ok.png" => ("200 OK", &png),
                    "/text" => ("200 OK", b"hello"),
                    _ => ("404 Not Found", b""),
                };
                let head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = stream.write_all(head.as_bytes()).and_then(|_| stream.write_all(body));
            }
        });
        format!("http://{addr}")
    }

    fn wait(images: &RemoteImages, url: &str, ctx: &egui::Context) -> Status {
        for _ in 0..500 {
            let status = images.get(url, ctx);
            if status != Status::Loading {
                return status;
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!("still loading: {url}");
    }

    #[test]
    fn downloads_caches_and_reports_failures() {
        let dir = crate::document::tests::temp_dir().join("images");
        let base = serve();
        let ctx = egui::Context::default();
        let images = RemoteImages::with_dir(Some(dir.clone()));

        let ok = format!("{base}/ok.png");
        assert_eq!(images.get(&ok, &ctx), Status::Loading);
        let Status::Ready(path) = wait(&images, &ok, &ctx) else { panic!() };
        assert_eq!(path, dir.join(format!("{}.png", cache_name(&ok))));
        assert_eq!(fs::read(&path).unwrap(), fs::read("design/main-window.png").unwrap());

        assert_eq!(wait(&images, &format!("{base}/missing.png"), &ctx), Status::Failed("HTTP 404".into()));
        assert_eq!(
            wait(&images, &format!("{base}/text"), &ctx),
            Status::Failed("Can't show this image type".into())
        );

        // A new session finds the file in the cache without downloading.
        let again = RemoteImages::with_dir(Some(dir.clone()));
        assert_eq!(again.get(&ok, &ctx), Status::Ready(path));
        assert!(again.shared.lock().workers == 0);

        // Failures are retried after forget_failures.
        let missing = format!("{base}/missing.png");
        images.forget_failures();
        assert_eq!(images.get(&missing, &ctx), Status::Loading);
    }

    #[test]
    fn eviction_drops_oldest_first() {
        let dir = crate::document::tests::temp_dir();
        let old = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000);
        for (i, name) in ["a.png", "b.png", "c.png"].iter().enumerate() {
            let path = dir.join(name);
            fs::write(&path, [0u8; 10]).unwrap();
            let file = fs::File::options().write(true).open(&path).unwrap();
            file.set_modified(old + Duration::from_secs(i as u64)).unwrap();
        }
        // "a" is the oldest but is the file just stored, so "b" goes instead.
        evict(&dir, 20, &dir.join("a.png"));
        assert!(dir.join("a.png").exists());
        assert!(!dir.join("b.png").exists());
        assert!(dir.join("c.png").exists());
    }

    #[test]
    fn names_and_schemes() {
        assert_eq!(cache_name("https://e.com/x.png"), cache_name("https://e.com/x.png"));
        assert_ne!(cache_name("https://e.com/x.png"), cache_name("https://e.com/y.png"));
        assert_eq!(cache_name("").len(), 32);
        assert!(is_remote("https://e.com/x.png"));
        assert!(is_remote("HTTP://e.com/x.png"));
        assert!(!is_remote("ftp://e.com/x.png"));
        assert!(!is_remote("img/x.png"));
    }

    /// Needs the network: `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn downloads_over_https() {
        let bytes = download(&agent(), "https://www.rust-lang.org/static/images/rust-logo-blk.svg").unwrap();
        assert!(bytes.starts_with(b"<?xml") || bytes.starts_with(b"<svg"));
    }
}
