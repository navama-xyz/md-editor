//! Watches the opened folder for changes made outside the app.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

use eframe::egui;
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};

pub struct FolderWatcher {
    _watcher: RecommendedWatcher,
    rx: Receiver<Vec<PathBuf>>,
}

impl FolderWatcher {
    pub fn new(root: &Path, ctx: &egui::Context) -> notify::Result<Self> {
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            if let Ok(event) = res
                && !matches!(event.kind, EventKind::Access(_))
            {
                let _ = tx.send(event.paths);
                ctx.request_repaint();
            }
        })?;
        watcher.watch(root, RecursiveMode::Recursive)?;
        Ok(Self { _watcher: watcher, rx })
    }

    /// Paths touched since the last call, or `None` if nothing happened.
    pub fn changes(&self) -> Option<Vec<PathBuf>> {
        let mut paths: Vec<PathBuf> = Vec::new();
        let mut any = false;
        while let Ok(batch) = self.rx.try_recv() {
            any = true;
            paths.extend(batch);
        }
        any.then_some(paths)
    }
}
