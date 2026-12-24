//! A small plugin for md-editor's own tests (RD v0.9 D-079): it is built by
//! `cargo test` and never published. On start it asks the app for its info
//! and state from its own thread, as a real plugin would, and stops cleanly.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

use egui_plugin::plugin::{Host, Running, StartResult};
use serde_json::json;

egui_plugin::export_plugin! {
    id: "test",
    name: "Test plugin",
    version: "0.0.1",
    author: "NAVAMA.xyz",
    description: "Used by md-editor's tests only.",
    feature: "test",
    start: start,
}

struct Test {
    stopped: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Running for Test {
    fn stop(mut self: Box<Self>) {
        self.stopped.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn start(host: Host) -> StartResult {
    let stopped = Arc::new(AtomicBool::new(false));
    let flag = stopped.clone();
    let thread = std::thread::spawn(move || {
        if flag.load(Ordering::SeqCst) {
            return;
        }
        let info = host.call("app.info", json!({}));
        let _ = host.call("test.report", json!({ "app": info.unwrap_or_else(|e| e.into()) }));
    });
    Ok(Box::new(Test { stopped, thread: Some(thread) }))
}
