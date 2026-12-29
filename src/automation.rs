//! Automation hooks (RD v0.7 FR-43, phase 20a): what a plugin can ask
//! md-editor through the plugin interface. A plugin's requests arrive through
//! an `egui_plugin` bridge and are answered here, on the UI thread, once a
//! frame.
//!
//! | Method | Params | Answer |
//! |---|---|---|
//! | `app.info` | – | name, version, plugin interface |
//! | `state.get` | – | folder, file, text, cursor, selection, view, sidebar, find bar, unsaved files, settings, window size |
//! | `commands.list` | – | every command: id, what it does, its params |
//! | `command.run` | `{id, params}` | runs one (the same actions as menu items, buttons and shortcuts) |
//! | `input.send` | `{events: [...]}` | simulated pointer and keyboard input; answered once the app has handled all of it |
//! | `screenshot` | – | `{png (base64), width, height}` of the window |
//! | `layout.get` | – | `{part: {x, y, width, height}}` of the main parts, as of the last frame |
//! | `status.set` | `{connected?, recording?}` | the MCP badge (FR-44): shown while connected, hidden while recording |
//! | `app.quit` | – | saves every file, then closes md-editor (the agent went away: `--mcp` ends with it) |
//! | `recording.prepare` | – | `{width, height}`: the frame size in pixels (even) |
//! | `recording.start` | `{fd, fps}` | writes the window as raw RGBA frames to `fd` (ffmpeg's input, in this process) at `fps`, with the agent's pointer drawn (FR-45) |
//! | `recording.stop` | – | writes the last frames, closes `fd`, then answers |
//!
//! It is a child module of `app`, so it can reach the app's own fields.

use std::collections::VecDeque;
use std::io::Write;
use std::os::fd::FromRawFd;
use std::sync::{Arc, mpsc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, ColorImage, Event, Key, Modifiers, PointerButton, Pos2, Rect, Shape, Stroke, pos2, vec2};
use egui_plugin::host::{Bridge, Plugin, Request};
use serde_json::{Value, json};

use super::MdEditorApp;
use crate::editing::{Edit, Format, ListKind};
use crate::layout::View;
use crate::ui::editor::Selection;

/// Simulated input, the pointer's glide and recorded frames advance once
/// per frame, paced at about 60 frames a second whatever the display's rate.
///
/// md-editor answers a plugin only while it draws frames: while the screen is
/// locked the compositor stops them, and an agent's calls wait. Agents that
/// run unattended run md-editor on a virtual display (README).
pub const FRAME: Duration = Duration::from_millis(16);

/// A running plugin and what it asked for.
pub struct Automation {
    bridge: Arc<Bridge>,
    /// Kept loaded while md-editor runs; dropping it stops the plugin.
    plugin: Option<Plugin>,
    /// An agent is connected: the MCP badge shows (FR-44).
    pub connected: bool,
    /// A video is being recorded: the badge hides (FR-45).
    pub recording: bool,
    /// Simulated input, one batch of events per frame.
    input: VecDeque<Vec<Event>>,
    /// `input.send` requests answered once their input is handled.
    input_replies: Vec<(usize, Request)>,
    /// How many input batches have been delivered so far.
    delivered: usize,
    /// How many of them the app has handled: those of finished frames.
    handled: usize,
    queued: usize,
    /// Where the simulated pointer is, and where and when it last pressed
    /// (drawn while recording, FR-45).
    pointer: Option<Pos2>,
    pressed: Option<(Pos2, f64)>,
    /// The frame size `recording.prepare` gave, and the frame writer.
    frame_size: [usize; 2],
    recorder: Option<Recorder>,
}

/// Sends the window's frames to ffmpeg at a steady rate (FR-45).
struct Recorder {
    frames: mpsc::Sender<Frame>,
    writer: JoinHandle<()>,
}

enum Frame {
    Image(Arc<ColorImage>),
    Stop,
}

impl Recorder {
    /// Writes raw RGBA frames of `size` to `fd` at `fps`: the newest window
    /// image each tick (the last one again when the window didn't change).
    fn start(fd: i32, fps: u32, size: [usize; 2]) -> Self {
        let (frames, rx) = mpsc::channel();
        let mut file = unsafe { std::fs::File::from_raw_fd(fd) };
        let writer = std::thread::spawn(move || {
            let tick = Duration::from_secs_f64(1.0 / f64::from(fps.max(1)));
            let mut buffer = vec![0u8; size[0] * size[1] * 4];
            let mut latest: Option<Arc<ColorImage>> = None;
            let mut next = Instant::now();
            loop {
                let now = Instant::now();
                if now >= next {
                    if let Some(image) = &latest {
                        fill(&mut buffer, image, size);
                        if file.write_all(&buffer).is_err() {
                            return; // ffmpeg went away
                        }
                    }
                    next += tick;
                    continue;
                }
                match rx.recv_timeout(next - now) {
                    Ok(Frame::Image(image)) => latest = Some(image),
                    Ok(Frame::Stop) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                }
            }
            if let Some(image) = &latest {
                fill(&mut buffer, image, size);
                let _ = file.write_all(&buffer);
            }
            let _ = file.flush();
            // Dropping the file closes ffmpeg's input: it finishes the video.
        });
        Self { frames, writer }
    }
}

/// Copies `image` into an RGBA buffer of `size`, cropped or padded with black.
fn fill(buffer: &mut [u8], image: &ColorImage, size: [usize; 2]) {
    let [w, h] = size;
    let [iw, ih] = image.resolution();
    buffer.fill(0);
    for y in 0..h.min(ih) {
        for x in 0..w.min(iw) {
            let [r, g, b, _] = image.pixels()[y * iw + x].to_srgba_unmultiplied();
            let at = (y * w + x) * 4;
            buffer[at..at + 4].copy_from_slice(&[r, g, b, 255]);
        }
    }
}

impl Automation {
    /// Loads the plugin at `path` for `feature` and starts it; its requests
    /// wake the UI.
    pub fn start(path: &std::path::Path, feature: &str, ctx: &egui::Context) -> Result<Self, String> {
        let waker = ctx.clone();
        let bridge = Bridge::new(move || waker.request_repaint());
        let plugin = egui_plugin::host::load(path, feature, bridge.clone()).map_err(|e| e.to_string())?;
        Ok(Self {
            bridge,
            plugin: Some(plugin),
            connected: false,
            recording: false,
            input: VecDeque::new(),
            input_replies: Vec::new(),
            delivered: 0,
            handled: 0,
            queued: 0,
            pointer: None,
            pressed: None,
            frame_size: [0, 0],
            recorder: None,
        })
    }

    /// The MCP badge shows (FR-44, design 20e/20f).
    pub fn badge(&self) -> bool {
        self.connected && !self.recording
    }

    /// The next batch of simulated input, for `raw_input_hook`.
    pub fn next_input(&mut self, now: f64) -> Option<Vec<Event>> {
        let batch = self.input.pop_front()?;
        self.delivered += 1;
        for event in &batch {
            match event {
                Event::PointerMoved(pos) => self.pointer = Some(*pos),
                Event::PointerButton { pos, pressed: true, .. } => {
                    self.pointer = Some(*pos);
                    self.pressed = Some((*pos, now));
                }
                _ => {}
            }
        }
        Some(batch)
    }

    /// Stops the plugin and unloads it (tests).
    #[cfg(test)]
    pub fn stop(&mut self) {
        self.plugin = None;
    }

    /// On exit: the process is ending, so the plugin is left loaded instead
    /// of stopped. Its threads may still be waiting on standard input or on
    /// the app, and unloading code that is still running would crash.
    pub fn leave(&mut self) {
        if let Some(recorder) = self.recorder.take() {
            let _ = recorder.frames.send(Frame::Stop);
            let _ = recorder.writer.join();
        }
        if let Some(plugin) = self.plugin.take() {
            std::mem::forget(plugin);
        }
    }

    /// The `input.send` requests to answer now. A batch reaches the app in the
    /// same frame `next_input` returns it, but is only handled later in that
    /// frame; an answer before that lets the agent read the state from before
    /// its input.
    fn handled_requests(&mut self) -> Vec<Request> {
        let handled = self.handled;
        let (done, waiting) = std::mem::take(&mut self.input_replies).into_iter().partition(|(until, _)| *until <= handled);
        self.input_replies = waiting;
        done.into_iter().map(|(_, request)| request).collect()
    }

    /// At the end of a frame: its input is handled now. While recording, also
    /// draws the agent's pointer and its click ring on top (design 20f) and
    /// captures the window.
    pub fn after_frame(&mut self, ctx: &egui::Context) {
        self.handled = self.delivered;
        let Some(recorder) = &self.recorder else {
            return;
        };
        let now = ctx.input(|i| i.time);
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Debug, egui::Id::unique("agent_pointer")));
        if let Some((at, when)) = self.pressed {
            let t = ((now - when) / 0.45) as f32;
            if t < 1.0 {
                let ring = crate::theme::ACCENT.gamma_multiply(0.8 * (1.0 - t));
                painter.circle_stroke(at, 7.0 + 12.0 * t, Stroke::new(2.0, ring));
                ctx.request_repaint_after(FRAME);
            }
        }
        if let Some(at) = self.pointer {
            draw_pointer(&painter, at);
        }
        let frames = recorder.frames.clone();
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |image| {
            let _ = frames.send(Frame::Image(image));
        })));
        ctx.request_repaint_after(FRAME);
    }
}

impl MdEditorApp {
    /// Answers the plugin's requests that arrived since the last frame.
    pub(super) fn serve_plugin(&mut self, ctx: &egui::Context) {
        let Some(automation) = self.automation.as_mut() else {
            return;
        };
        // Input handled in earlier frames: answer the requests that sent it.
        for request in automation.handled_requests() {
            request.respond(Ok(json!({ "delivered": true })));
        }
        if !automation.input.is_empty() || !automation.input_replies.is_empty() {
            ctx.request_repaint_after(FRAME);
        }
        for request in automation.bridge.take() {
            self.answer(request, ctx);
        }
    }

    fn answer(&mut self, request: Request, ctx: &egui::Context) {
        let params = request.params.clone();
        let answer = match request.method.as_str() {
            "app.info" => Ok(json!({
                "name": "md-editor",
                "version": crate::version::version(),
                "plugin_interface": egui_plugin::INTERFACE_VERSION,
            })),
            "state.get" => Ok(self.state_json(ctx)),
            "commands.list" => Ok(commands_json()),
            "command.run" => self.run_command(&params, ctx),
            "layout.get" => Ok(self.layout_json()),
            "status.set" => {
                let automation = self.automation.as_mut().expect("serving a plugin");
                if let Some(on) = params.get("connected").and_then(Value::as_bool) {
                    automation.connected = on;
                }
                if let Some(on) = params.get("recording").and_then(Value::as_bool) {
                    automation.recording = on;
                }
                Ok(json!({ "connected": automation.connected, "recording": automation.recording }))
            }
            "input.send" => match input_batches(&params) {
                Ok(batches) => {
                    let automation = self.automation.as_mut().expect("serving a plugin");
                    automation.queued += batches.len();
                    let until = automation.queued;
                    automation.input.extend(batches);
                    automation.input_replies.push((until, request));
                    ctx.request_repaint();
                    return;
                }
                Err(e) => Err(e),
            },
            "app.quit" => {
                // The agent disconnected: md-editor --mcp ends with it, as an
                // MCP stdio server does. Unsaved edits are saved first.
                let saved = self.save_all();
                self.allow_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                Ok(json!({ "closing": true, "saved": saved }))
            }
            "recording.prepare" => {
                let size = ctx.content_rect().size() * ctx.pixels_per_point();
                let even = |v: f32| (v.floor() as usize) & !1;
                let automation = self.automation.as_mut().expect("serving a plugin");
                automation.frame_size = [even(size.x), even(size.y)];
                Ok(json!({ "width": automation.frame_size[0], "height": automation.frame_size[1] }))
            }
            "recording.start" => {
                let automation = self.automation.as_mut().expect("serving a plugin");
                let fd = params.get("fd").and_then(Value::as_i64).filter(|fd| *fd > 2);
                let fps = params.get("fps").and_then(Value::as_u64).unwrap_or(30).clamp(1, 60) as u32;
                match fd {
                    _ if automation.recorder.is_some() => Err("already recording".into()),
                    _ if automation.frame_size[0] == 0 => Err("call recording.prepare first".into()),
                    None => Err("recording.start needs fd".into()),
                    Some(fd) => {
                        automation.recorder = Some(Recorder::start(fd as i32, fps, automation.frame_size));
                        automation.recording = true;
                        ctx.request_repaint();
                        Ok(json!({ "recording": true }))
                    }
                }
            }
            "recording.stop" => {
                let automation = self.automation.as_mut().expect("serving a plugin");
                automation.recording = false;
                match automation.recorder.take() {
                    Some(recorder) => {
                        let _ = recorder.frames.send(Frame::Stop);
                        // Answer once the last frames are written and ffmpeg's
                        // input is closed.
                        std::thread::spawn(move || {
                            let _ = recorder.writer.join();
                            request.respond(Ok(json!({ "recording": false })));
                        });
                        return;
                    }
                    None => Err("not recording".into()),
                }
            }
            "screenshot" => {
                let waker = ctx.clone();
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(
                    move |image| {
                        request.respond(png_json(&image));
                        waker.request_repaint();
                    },
                )));
                return;
            }
            other => Err(format!("unknown method {other}")),
        };
        request.respond(answer);
    }

    fn state_json(&self, ctx: &egui::Context) -> Value {
        let doc = self.active_doc();
        let (start, end) = self.selection;
        let unsaved: Vec<String> =
            self.docs.iter().filter(|d| d.is_dirty()).map(|d| d.path.display().to_string()).collect();
        let screen = ctx.content_rect();
        json!({
            "folder": self.folder.as_ref().map(|f| f.root.display().to_string()),
            "file": doc.map(|d| d.path.display().to_string()),
            "text": doc.map(|d| d.text.clone()),
            "cursor": self.cursor,
            "selection": { "start": start.min(end), "end": start.max(end) },
            "line": self.cursor_line_col().0,
            "column": self.cursor_line_col().1,
            "words": self.word_count(),
            "view": self.layout.saved.view.key(),
            "sidebar": {
                "shown": self.layout.saved.sidebar_shown,
                "width": self.layout.saved.sidebar_width,
                "tab": match self.sidebar_tab { super::SidebarTab::Files => "files", super::SidebarTab::Outline => "outline" },
            },
            "find": { "open": self.find.open, "replace": self.find.replace, "matches": self.find.matches.len() },
            "unsaved": unsaved,
            "menu_open": self.menu_open,
            "settings_open": self.settings_open,
            "about_open": self.about_open,
            "plugins_open": self.plugins.is_some(),
            "notice": self.notice,
            "settings": {
                "editor_font": self.settings.editor_font,
                "editor_font_size": self.settings.editor_font_size,
                "word_wrap": self.settings.word_wrap,
                "preview_text_size": self.settings.preview_text_size,
            },
            "window": { "width": screen.width(), "height": screen.height() },
        })
    }

    fn layout_json(&self) -> Value {
        let mut parts = serde_json::Map::new();
        for (name, rect) in &self.ui_rects_last {
            parts.insert((*name).to_owned(), rect_json(*rect));
        }
        Value::Object(parts)
    }

    fn run_command(&mut self, params: &Value, ctx: &egui::Context) -> Result<Value, String> {
        let id = params.get("id").and_then(Value::as_str).ok_or("command.run needs an id")?;
        let args = params.get("params").cloned().unwrap_or(Value::Null);
        let text = |key: &str| args.get(key).and_then(Value::as_str).ok_or(format!("{id} needs \"{key}\""));
        let has_doc = self.active_doc().is_some();
        let need_doc = || if has_doc { Ok(()) } else { Err("no file is open".to_owned()) };
        match id {
            "folder.open" => {
                let dir = std::path::PathBuf::from(text("path")?);
                if !dir.is_dir() {
                    return Err(format!("not a folder: {}", dir.display()));
                }
                self.open_folder(dir, ctx);
            }
            "file.open" => {
                let file = std::path::PathBuf::from(text("path")?);
                if !file.is_file() {
                    return Err(format!("not a file: {}", file.display()));
                }
                self.open_picked_file(file, ctx);
            }
            "file.save" => {
                need_doc()?;
                self.save_active();
            }
            "view.set" => {
                let view = View::from_key(text("view")?).ok_or("view is split, editor or preview")?;
                self.set_view(view);
            }
            "sidebar.toggle" => self.layout.toggle_sidebar(ctx.input(|i| i.time)),
            "sidebar.tab" => {
                self.sidebar_tab = match text("tab")? {
                    "files" => super::SidebarTab::Files,
                    "outline" => super::SidebarTab::Outline,
                    _ => return Err("tab is files or outline".into()),
                };
            }
            "find.open" | "replace.open" => {
                need_doc()?;
                self.open_find(id == "replace.open");
            }
            "find.close" => self.find_action = Some(crate::ui::find_bar::Action::Close),
            "editor.select" => {
                need_doc()?;
                let at = |key: &str| args.get(key).and_then(Value::as_u64).map(|v| v as usize);
                let start = at("start").ok_or("editor.select needs start")?;
                let end = at("end").unwrap_or(start);
                self.set_selection = Some(Selection { start, end, focus: true });
            }
            "editor.insert" => {
                need_doc()?;
                let insert = text("text")?.to_owned();
                let doc = self.active_doc().expect("checked");
                let (start, end) = self.editor_selection(ctx, doc);
                let mut new = doc.text.clone();
                new.replace_range(start..end, &insert);
                let at = start + insert.len();
                self.apply_edit(Edit { text: new, start: at, end: at }, ctx);
            }
            "format.bold" | "format.italic" | "format.strike" | "format.code" | "format.link" | "format.image"
            | "format.heading" | "format.list" => {
                need_doc()?;
                let format = match id {
                    "format.bold" => Format::Bold,
                    "format.italic" => Format::Italic,
                    "format.strike" => Format::Strike,
                    "format.code" => Format::Code,
                    "format.link" => Format::Link,
                    "format.image" => Format::Image,
                    "format.heading" => match args.get("level").and_then(Value::as_u64) {
                        Some(level @ 0..=6) => Format::Heading(level as u8),
                        None => Format::CycleHeading,
                        _ => return Err("level is 0 to 6".into()),
                    },
                    _ => Format::List(match text("kind")? {
                        "bullet" => ListKind::Bullet,
                        "numbered" => ListKind::Numbered,
                        "task" => ListKind::Task { checked: false },
                        _ => return Err("kind is bullet, numbered or task".into()),
                    }),
                };
                self.format(format, ctx);
            }
            "wrap.toggle" => self.change_settings(ctx, |s| s.word_wrap = !s.word_wrap),
            "export.docx" => {
                need_doc()?;
                let out = std::path::PathBuf::from(text("path")?);
                let page = match args.get("page").and_then(Value::as_str).unwrap_or("a4") {
                    "a4" => md2docx::PageSize::A4,
                    "letter" => md2docx::PageSize::Letter,
                    _ => return Err("page is a4 or letter".into()),
                };
                let path = self.active_doc().expect("checked").path.clone();
                self.export_pending = Some((path, page));
                self.finish_export(out, ctx);
                return Ok(json!({ "notice": self.notice }));
            }
            "menu.open" => self.menu_open = true,
            "menu.close" => self.menu_open = false,
            "settings.open" => self.open_settings(),
            "settings.close" => self.settings_open = false,
            "about.open" => self.open_about(),
            "about.close" => self.about_open = false,
            "plugins.open" => self.open_plugins(),
            "plugins.close" => self.plugins = None,
            "plugins.install_from" => {
                // What picking this file in Install from file… does (the
                // system's file dialog is out of an agent's reach).
                let file = std::path::PathBuf::from(text("path")?);
                if self.plugins.is_none() {
                    self.open_plugins();
                }
                let window = self.plugins.as_mut().expect("just opened");
                window.picked(file);
                ctx.request_repaint();
                return Ok(json!({ "asking": window.confirm.is_some(), "refused": window.error }));
            }
            other => return Err(format!("unknown command {other}")),
        }
        ctx.request_repaint();
        Ok(json!({ "ok": true }))
    }
}

/// Every command `command.run` takes.
fn commands_json() -> Value {
    let c = |id: &str, does: &str, params: Value| json!({ "id": id, "does": does, "params": params });
    let none = json!({});
    Value::Array(vec![
        c("folder.open", "Open a folder (Ctrl+O)", json!({ "path": "absolute folder path" })),
        c("file.open", "Open a Markdown file (Ctrl+Shift+O)", json!({ "path": "absolute file path" })),
        c("file.save", "Save the open file (Ctrl+S)", none.clone()),
        c("view.set", "Split, Editor only or Preview only (Ctrl+Alt+1/2/3)", json!({ "view": "split | editor | preview" })),
        c("sidebar.toggle", "Hide or show the sidebar (Ctrl+\\)", none.clone()),
        c("sidebar.tab", "Show the Files or Outline tab", json!({ "tab": "files | outline" })),
        c("find.open", "Open the find bar (Ctrl+F)", none.clone()),
        c("replace.open", "Open find and replace (Ctrl+H)", none.clone()),
        c("find.close", "Close the find bar (Escape)", none.clone()),
        c("editor.select", "Select text in the editor, by char index", json!({ "start": "char index", "end": "char index (optional)" })),
        c("editor.insert", "Type text at the selection, replacing it", json!({ "text": "text" })),
        c("format.bold", "Bold (Ctrl+B)", none.clone()),
        c("format.italic", "Italic (Ctrl+I)", none.clone()),
        c("format.strike", "Strikethrough (Ctrl+Shift+X)", none.clone()),
        c("format.code", "Code (Ctrl+E)", none.clone()),
        c("format.link", "Link (Ctrl+K)", none.clone()),
        c("format.image", "Image", none.clone()),
        c("format.heading", "Heading level, or cycle without one (Ctrl+0…6)", json!({ "level": "0-6 (optional)" })),
        c("format.list", "List (Ctrl+Shift+7/8/9)", json!({ "kind": "bullet | numbered | task" })),
        c("wrap.toggle", "Word wrap on or off (Alt+Z)", none.clone()),
        c("export.docx", "Export the open file as DOCX, without the save dialog", json!({ "path": "absolute .docx path", "page": "a4 | letter (optional)" })),
        c("menu.open", "Open the ☰ menu", none.clone()),
        c("menu.close", "Close the ☰ menu", none.clone()),
        c("settings.open", "Open Settings (Ctrl+,)", none.clone()),
        c("settings.close", "Close Settings", none.clone()),
        c("about.open", "Open About md-editor", none.clone()),
        c("about.close", "Close About md-editor", none.clone()),
        c("plugins.open", "Open the Plugins window", none.clone()),
        c("plugins.close", "Close the Plugins window", none.clone()),
        c("plugins.install_from", "Install from file… with this file, as if picked in the file dialog: shows the confirmation, or why the file is refused", json!({ "path": "absolute path of a .so" })),
    ])
}

fn rect_json(rect: Rect) -> Value {
    json!({ "x": rect.left(), "y": rect.top(), "width": rect.width(), "height": rect.height() })
}

/// Simulated input (`input.send`): each event becomes one or more frames.
///
/// | Event | Fields |
/// |---|---|
/// | `move` | `x, y` |
/// | `press` / `release` | `x, y`, `button` (`primary`, `secondary`, `middle`), `modifiers` |
/// | `click` | `x, y`, `button`, `modifiers`: move, press, release |
/// | `drag` | `from: [x, y]`, `to: [x, y]`, `steps` (default 10), `button`: press, moves, release |
/// | `key` | `key` (egui name: `S`, `Enter`, `Backslash`…), `modifiers`, `pressed` (omit for a tap) |
/// | `text` | `text`: typed as is |
/// | `scroll` | `x, y`, `dx, dy` in points |
///
/// `modifiers`: `{ctrl, shift, alt}`.
fn input_batches(params: &Value) -> Result<Vec<Vec<Event>>, String> {
    let events = params.get("events").and_then(Value::as_array).ok_or("input.send needs events")?;
    let mut batches = Vec::new();
    for event in events {
        let kind = event.get("type").and_then(Value::as_str).ok_or("each event needs a type")?;
        let num = |key: &str| event.get(key).and_then(Value::as_f64).map(|v| v as f32);
        let point = |key: &str| -> Option<Pos2> {
            let p = event.get(key)?.as_array()?;
            Some(pos2(p.first()?.as_f64()? as f32, p.get(1)?.as_f64()? as f32))
        };
        let at = || -> Result<Pos2, String> {
            Ok(pos2(num("x").ok_or(format!("{kind} needs x"))?, num("y").ok_or(format!("{kind} needs y"))?))
        };
        let modifiers = modifiers(event.get("modifiers"));
        let button = match event.get("button").and_then(Value::as_str).unwrap_or("primary") {
            "primary" => PointerButton::Primary,
            "secondary" => PointerButton::Secondary,
            "middle" => PointerButton::Middle,
            other => return Err(format!("unknown button {other}")),
        };
        let press = |pos, pressed| Event::PointerButton { pos, button, pressed, modifiers };
        match kind {
            "move" => batches.push(vec![Event::PointerMoved(at()?)]),
            "press" | "release" => {
                let pos = at()?;
                batches.push(vec![Event::PointerMoved(pos), press(pos, kind == "press")]);
            }
            "click" => {
                let pos = at()?;
                batches.push(vec![Event::PointerMoved(pos)]);
                batches.push(vec![press(pos, true)]);
                batches.push(vec![press(pos, false)]);
            }
            "drag" => {
                let from = point("from").ok_or("drag needs from: [x, y]")?;
                let to = point("to").ok_or("drag needs to: [x, y]")?;
                let steps = event.get("steps").and_then(Value::as_u64).unwrap_or(10).clamp(1, 600) as usize;
                batches.push(vec![Event::PointerMoved(from)]);
                batches.push(vec![press(from, true)]);
                for i in 1..=steps {
                    batches.push(vec![Event::PointerMoved(from.lerp(to, i as f32 / steps as f32))]);
                }
                batches.push(vec![press(to, false)]);
            }
            "key" => {
                let name = event.get("key").and_then(Value::as_str).ok_or("key needs a key")?;
                let key = Key::from_name(name).ok_or(format!("unknown key {name}"))?;
                let key_event = |pressed| Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers };
                match event.get("pressed").and_then(Value::as_bool) {
                    Some(pressed) => batches.push(vec![key_event(pressed)]),
                    None => {
                        batches.push(vec![key_event(true)]);
                        batches.push(vec![key_event(false)]);
                    }
                }
            }
            "text" => {
                let text = event.get("text").and_then(Value::as_str).ok_or("text needs text")?;
                batches.push(vec![Event::Text(text.to_owned())]);
            }
            "scroll" => {
                let pos = at()?;
                let delta = vec2(num("dx").unwrap_or(0.0), num("dy").unwrap_or(0.0));
                batches.push(vec![
                    Event::PointerMoved(pos),
                    Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta,
                        phase: egui::TouchPhase::Move,
                        source: egui::MouseWheelSource::Unknown,
                        modifiers,
                    },
                ]);
            }
            other => return Err(format!("unknown event type {other}")),
        }
    }
    Ok(batches)
}

fn modifiers(value: Option<&Value>) -> Modifiers {
    let on = |key: &str| value.and_then(|m| m.get(key)).and_then(Value::as_bool).unwrap_or(false);
    Modifiers { alt: on("alt"), ctrl: on("ctrl"), shift: on("shift"), mac_cmd: false, command: on("ctrl") }
}

/// The window as a PNG, base64-encoded.
fn png_json(image: &egui::ColorImage) -> Result<Value, String> {
    let [width, height] = image.resolution();
    let pixels: Vec<u8> = image.pixels().iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
    let buffer = image::RgbaImage::from_raw(width as u32, height as u32, pixels).ok_or("bad screenshot size")?;
    let mut png = Vec::new();
    buffer
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(json!({ "png": base64(&png), "width": width, "height": height }))
}

/// Standard base64 with padding.
fn base64(data: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ABC[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// The agent's pointer (design 20f): a white arrow with a dark outline, its
/// tip at `at`.
fn draw_pointer(painter: &egui::Painter, at: Pos2) {
    const SCALE: f32 = 1.4;
    let p = |x: f32, y: f32| at + vec2(x, y) * SCALE;
    // The arrow is concave: filled as two convex parts, outlined as one.
    let head = vec![p(0.0, 0.0), p(0.0, 17.0), p(4.5, 13.0), p(7.6, 12.0), p(13.0, 12.0)];
    let tail = vec![p(4.5, 13.0), p(7.5, 20.0), p(10.5, 18.8), p(7.6, 12.0)];
    let outline = vec![p(0.0, 0.0), p(0.0, 17.0), p(4.5, 13.0), p(7.5, 20.0), p(10.5, 18.8), p(7.6, 12.0), p(13.0, 12.0)];
    painter.add(Shape::convex_polygon(head, Color32::WHITE, Stroke::NONE));
    painter.add(Shape::convex_polygon(tail, Color32::WHITE, Stroke::NONE));
    painter.add(Shape::closed_line(outline, Stroke::new(1.2, crate::theme::BG)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_are_cropped_or_padded_to_the_video_size() {
        let image = ColorImage::new([3, 1], vec![Color32::RED, Color32::GREEN, Color32::BLUE]);
        let mut buffer = vec![9u8; 2 * 2 * 4];
        fill(&mut buffer, &image, [2, 2]);
        // Row 0: red, green (blue cropped); row 1: padded black.
        assert_eq!(&buffer[..8], &[255, 0, 0, 255, 0, 255, 0, 255]);
        assert_eq!(&buffer[8..], &[0; 8]);
    }

    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn input_becomes_one_batch_per_frame() {
        let batches = input_batches(&json!({ "events": [
            { "type": "click", "x": 10, "y": 20 },
            { "type": "key", "key": "S", "modifiers": { "ctrl": true } },
            { "type": "text", "text": "hi" },
            { "type": "drag", "from": [0, 0], "to": [100, 0], "steps": 4 },
        ]}))
        .unwrap();
        // click: move, press, release; key tap: down, up; text: 1; drag: move, press, 4 moves, release.
        assert_eq!(batches.len(), 3 + 2 + 1 + 7);
        assert!(matches!(batches[1][0], Event::PointerButton { pressed: true, .. }));
        assert!(matches!(batches[3][0], Event::Key { key: Key::S, pressed: true, modifiers, .. } if modifiers.ctrl));
        assert!(matches!(&batches[5][0], Event::Text(t) if t == "hi"));
        assert!(matches!(batches[11][0], Event::PointerMoved(p) if p == pos2(100.0, 0.0)));
    }

    #[test]
    fn bad_input_is_refused_with_the_reason() {
        assert_eq!(input_batches(&json!({})).unwrap_err(), "input.send needs events");
        let err = input_batches(&json!({ "events": [{ "type": "key", "key": "Nope" }] })).unwrap_err();
        assert_eq!(err, "unknown key Nope");
        let err = input_batches(&json!({ "events": [{ "type": "click", "x": 1 }] })).unwrap_err();
        assert_eq!(err, "click needs y");
    }

    /// md-editor loads the test plugin (examples/test_plugin.rs) the way it
    /// loads the MCP plugin, and the plugin's requests reach the UI thread.
    #[test]
    fn a_plugin_is_loaded_and_its_requests_arrive() {
        let ctx = egui::Context::default();
        let path = crate::plugins::tests::test_plugin();
        assert!(Automation::start(&path, "mcp", &ctx).err().unwrap().contains("provides \"test\""));
        let mut automation = Automation::start(&path, "test", &ctx).unwrap();
        let mut report = None;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while report.is_none() && std::time::Instant::now() < deadline {
            for request in automation.bridge.take() {
                match request.method.clone().as_str() {
                    "app.info" => request.respond(Ok(json!({ "name": "md-editor" }))),
                    "test.report" => {
                        report = Some(request.params.clone());
                        request.respond(Ok(Value::Null));
                    }
                    other => request.respond(Err(format!("unknown method {other}"))),
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(report, Some(json!({ "app": { "name": "md-editor" } })));
        assert!(!automation.badge(), "no badge until the plugin says it is connected");
        automation.connected = true;
        assert!(automation.badge());
        automation.recording = true;
        assert!(!automation.badge(), "hidden while recording");
        automation.stop();
    }

    /// An agent that reads the text right after a click must get the text the
    /// click made, so the click is answered after the frame that handles it (#36).
    #[test]
    fn input_is_answered_after_the_frame_that_handles_it() {
        let ctx = egui::Context::default();
        let mut automation = Automation::start(&crate::plugins::tests::test_plugin(), "test", &ctx).unwrap();
        // Any request of the plugin's will do: its first one.
        let deadline = Instant::now() + Duration::from_secs(10);
        let request = loop {
            if let Some(request) = automation.bridge.take().pop() {
                break request;
            }
            assert!(Instant::now() < deadline, "the test plugin asked nothing");
            std::thread::sleep(Duration::from_millis(5));
        };
        let batches = input_batches(&json!({ "events": [{ "type": "click", "x": 10, "y": 20 }] })).unwrap();
        automation.queued += batches.len();
        automation.input_replies.push((automation.queued, request));
        automation.input.extend(batches);
        for _ in 0..3 {
            assert!(automation.next_input(0.0).is_some());
            assert!(automation.handled_requests().is_empty(), "answered before the app handled it");
            automation.after_frame(&ctx);
        }
        let done = automation.handled_requests();
        assert_eq!(done.len(), 1);
        for request in done {
            request.respond(Ok(Value::Null));
        }
        // The plugin's next request, so that it can stop.
        while Instant::now() < deadline {
            if let Some(request) = automation.bridge.take().pop() {
                request.respond(Ok(Value::Null));
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        automation.stop();
    }

    #[test]
    fn every_command_has_an_id_and_a_description() {
        let list = commands_json();
        let list = list.as_array().unwrap();
        assert!(list.len() > 20);
        for c in list {
            assert!(c["id"].as_str().is_some_and(|s| s.contains('.')));
            assert!(c["does"].as_str().is_some_and(|s| !s.is_empty()));
        }
    }
}

