//! Gives memory back to the system after another note is opened (RD v0.13
//! NFR-17), and after a pause in the work (selecting all of a big note needs
//! room for a moment). Laying out a big note takes hundreds of MB for a moment; the C
//! library keeps what the app has freed, so it has to be asked to let go.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui;

/// After the switch: by then the new note is drawn, and egui has dropped the
/// old one's laid out text.
const DELAY: Duration = Duration::from_secs(1);
/// Less than this isn't worth the work.
const WORTH_IT: usize = 4 * 1024 * 1024;
/// The same in a pause: typing on would need some of it again.
const WORTH_IT_IN_A_PAUSE: usize = 16 * 1024 * 1024;

#[derive(Default)]
pub struct Trimmer {
    note: Option<PathBuf>,
    due: Option<Instant>,
    pause: Option<Instant>,
}

impl Trimmer {
    /// Call every frame with the open note.
    pub fn update(&mut self, note: Option<&Path>, ctx: &egui::Context) {
        let now = Instant::now();
        if self.note.as_deref() != note {
            self.note = note.map(Path::to_owned);
            self.due = Some(now + DELAY);
        }
        if ctx.input(|i| !i.events.is_empty()) {
            self.pause = Some(now + DELAY);
        }
        match self.pause {
            Some(pause) if pause <= now => {
                self.pause = None;
                give_back(WORTH_IT_IN_A_PAUSE);
            }
            Some(pause) => ctx.request_repaint_after(pause - now),
            None => {}
        }
        match self.due {
            Some(due) if due <= now => {
                self.due = None;
                give_back(WORTH_IT);
            }
            Some(due) => ctx.request_repaint_after(due - now),
            None => {}
        }
    }
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
fn give_back(worth_it: usize) {
    // SAFETY: both only look at or tidy the C library's own free memory, and
    // may be called from any thread at any time.
    unsafe {
        if libc::mallinfo2().fordblks > worth_it {
            libc::malloc_trim(0);
        }
    }
}

/// Other C libraries have no such call.
#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
fn give_back(_worth_it: usize) {}
