//! Scroll sync between the editor and the preview (FR-02).
//!
//! Each top-level Markdown block gives a pair of matching positions: where it
//! starts in the editor and where it starts in the preview. A scroll offset is
//! mapped from one pane to the other by interpolating between those pairs.
//! Only the pane the user is scrolling (the "leader") drives the other one,
//! so the panes never chase each other.

use std::path::{Path, PathBuf};

/// Matching positions in both panes, both strictly increasing.
#[derive(Debug, Default, PartialEq)]
pub struct Pairs {
    editor: Vec<f32>,
    preview: Vec<f32>,
}

impl Pairs {
    /// Builds pairs from block start positions plus each pane's content end.
    /// Pairs that would go backwards in either pane are skipped.
    pub fn new(
        blocks: impl IntoIterator<Item = (f32, f32)>,
        editor_end: f32,
        preview_end: f32,
    ) -> Self {
        let mut pairs = Pairs { editor: vec![0.0], preview: vec![0.0] };
        for (e, p) in blocks.into_iter().chain([(editor_end, preview_end)]) {
            let (&last_e, &last_p) = (pairs.editor.last().unwrap(), pairs.preview.last().unwrap());
            if e > last_e && p > last_p {
                pairs.editor.push(e);
                pairs.preview.push(p);
            }
        }
        pairs
    }

    pub fn editor_to_preview(&self, y: f32) -> f32 {
        interpolate(&self.editor, &self.preview, y)
    }

    pub fn preview_to_editor(&self, y: f32) -> f32 {
        interpolate(&self.preview, &self.editor, y)
    }
}

/// Piecewise-linear map from `xs` to `ys` (both increasing, same length ≥ 1).
fn interpolate(xs: &[f32], ys: &[f32], x: f32) -> f32 {
    let i = xs.partition_point(|&v| v <= x);
    if i == 0 {
        return ys[0];
    }
    if i >= xs.len() {
        return ys[xs.len() - 1] + (x - xs[xs.len() - 1]);
    }
    let (x0, x1, y0, y1) = (xs[i - 1], xs[i], ys[i - 1], ys[i]);
    y0 + (x - x0) / (x1 - x0) * (y1 - y0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leader {
    Editor,
    Preview,
}

/// What one pane reported this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct PaneScroll {
    pub offset: f32,
    pub max_offset: f32,
}

#[derive(Default)]
pub struct ScrollSync {
    file: Option<PathBuf>,
    last_editor: f32,
    last_preview: f32,
    /// Offsets to apply on the next frame.
    pub set_editor: Option<f32>,
    pub set_preview: Option<f32>,
    /// Frames left to re-check the follower after a jump: the preview measures
    /// newly shown blocks on arrival, which can move the target a little.
    settle: (Option<Leader>, u8),
}

impl ScrollSync {
    pub fn update(&mut self, file: &Path, editor: PaneScroll, preview: PaneScroll, leader: Leader, pairs: &Pairs) {
        if self.file.as_deref() != Some(file) {
            // New file: both panes start at their own positions.
            self.file = Some(file.to_owned());
            self.last_editor = editor.offset;
            self.last_preview = preview.offset;
            return;
        }
        let editor_moved = (editor.offset - self.last_editor).abs() > 0.5;
        let preview_moved = (preview.offset - self.last_preview).abs() > 0.5;
        let moved = match leader {
            Leader::Editor => editor_moved,
            Leader::Preview => preview_moved,
        };
        let settling = self.settle.0 == Some(leader) && self.settle.1 > 0;
        if moved {
            self.settle = (Some(leader), 2);
        } else if settling {
            self.settle.1 -= 1;
        } else {
            self.settle = (None, 0);
        }
        if moved || settling {
            match leader {
                Leader::Editor => {
                    let target = pairs.editor_to_preview(editor.offset).clamp(0.0, preview.max_offset.max(0.0));
                    if (target - preview.offset).abs() > 0.5 {
                        self.set_preview = Some(target);
                    }
                }
                Leader::Preview => {
                    let target = pairs.preview_to_editor(preview.offset).clamp(0.0, editor.max_offset.max(0.0));
                    if (target - editor.offset).abs() > 0.5 {
                        self.set_editor = Some(target);
                    }
                }
            }
        }
        self.last_editor = editor.offset;
        self.last_preview = preview.offset;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pane(offset: f32) -> PaneScroll {
        PaneScroll { offset, max_offset: 10_000.0 }
    }

    #[test]
    fn interpolates_between_pairs() {
        let pairs = Pairs::new([(100.0, 50.0), (300.0, 450.0)], 500.0, 650.0);
        assert_eq!(pairs.editor_to_preview(0.0), 0.0);
        assert_eq!(pairs.editor_to_preview(50.0), 25.0);
        assert_eq!(pairs.editor_to_preview(200.0), 250.0);
        assert_eq!(pairs.editor_to_preview(400.0), 550.0);
        assert_eq!(pairs.preview_to_editor(250.0), 200.0);
        // Past the end, both move together.
        assert_eq!(pairs.editor_to_preview(520.0), 670.0);
    }

    #[test]
    fn skips_pairs_that_go_backwards() {
        let pairs = Pairs::new([(100.0, 100.0), (50.0, 200.0), (200.0, 150.0), (300.0, 300.0)], 400.0, 400.0);
        // (50, 200) goes back in the editor and is dropped; (200, 150) still moves forward.
        assert_eq!(pairs.editor, vec![0.0, 100.0, 200.0, 300.0, 400.0]);
        assert_eq!(pairs.preview, vec![0.0, 100.0, 150.0, 300.0, 400.0]);
    }

    #[test]
    fn leader_drives_the_other_pane() {
        let pairs = Pairs::new([(100.0, 200.0)], 1000.0, 2000.0);
        let mut sync = ScrollSync::default();
        let file = Path::new("/a.md");
        sync.update(file, pane(0.0), pane(0.0), Leader::Editor, &pairs);
        assert_eq!(sync.set_preview, None);

        sync.update(file, pane(50.0), pane(0.0), Leader::Editor, &pairs);
        assert_eq!(sync.set_preview, Some(100.0));
        sync.set_preview = None;

        // The preview moving because we set it doesn't drive the editor back.
        sync.update(file, pane(50.0), pane(100.0), Leader::Editor, &pairs);
        assert_eq!(sync.set_editor, None);

        sync.update(file, pane(50.0), pane(400.0), Leader::Preview, &pairs);
        assert_eq!(sync.set_editor, Some(200.0));
    }

    #[test]
    fn follower_is_corrected_once_new_heights_arrive() {
        let file = Path::new("/a.md");
        let mut sync = ScrollSync::default();
        let estimated = Pairs::new([(100.0, 200.0)], 1000.0, 2000.0);
        sync.update(file, pane(0.0), pane(0.0), Leader::Editor, &estimated);
        sync.update(file, pane(100.0), pane(0.0), Leader::Editor, &estimated);
        assert_eq!(sync.set_preview.take(), Some(200.0));

        // The preview measured the block: it really starts at 260.
        let measured = Pairs::new([(100.0, 260.0)], 1000.0, 2000.0);
        sync.update(file, pane(100.0), pane(200.0), Leader::Editor, &measured);
        assert_eq!(sync.set_preview.take(), Some(260.0));

        // After settling, a still editor no longer drives the preview.
        sync.update(file, pane(100.0), pane(260.0), Leader::Editor, &measured);
        sync.update(file, pane(100.0), pane(260.0), Leader::Editor, &Pairs::new([(100.0, 300.0)], 1000.0, 2000.0));
        assert_eq!(sync.set_preview, None);
    }

    #[test]
    fn targets_are_clamped_and_new_files_reset() {
        let pairs = Pairs::new([], 100.0, 1000.0);
        let mut sync = ScrollSync::default();
        sync.update(Path::new("/a.md"), pane(0.0), pane(0.0), Leader::Editor, &pairs);
        let short = PaneScroll { offset: 0.0, max_offset: 300.0 };
        sync.update(Path::new("/a.md"), pane(90.0), short, Leader::Editor, &pairs);
        assert_eq!(sync.set_preview, Some(300.0));
        sync.set_preview = None;

        sync.update(Path::new("/b.md"), pane(500.0), pane(0.0), Leader::Editor, &pairs);
        assert_eq!(sync.set_preview, None);
    }
}
