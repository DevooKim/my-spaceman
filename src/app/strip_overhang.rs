//! My Spaceman (MY-139): a Scroll strip keeps every column that reaches the display at its place,
//! past a free display edge however little of it shows, so a tile's window center can lie off
//! every display. Observation, stranded-window recovery and parking judge a window by its
//! center; each consults the frames recorded here and treats a window found at one as a healthy
//! tile of its workspace. A window off screen for any other reason is handled as before.

use std::collections::HashMap;

use super::{WorkspaceBackend, runtime::WorkspaceRuntime};
use crate::{
    PhysicalWindowId, Rect, Settings, WorkspaceId,
    macos::strip_overhang::{StripFrames, placed_at, placed_by_strip},
};

/// The frames each Scroll workspace's strip last asked for whose window's center lies off its
/// display. A hidden workspace keeps its last ones, which parking reads.
#[derive(Debug, Default)]
pub(super) struct StripOverhang(HashMap<WorkspaceId, StripFrames>);

impl StripOverhang {
    /// Whether `window`, now at `frame`, is where a strip put it past a free edge.
    pub(super) fn accepts(&self, window: &PhysicalWindowId, frame: Rect) -> bool {
        self.0
            .values()
            .any(|frames| placed_by_strip(frames, window, frame))
    }

    fn all(&self) -> StripFrames {
        self.0
            .values()
            .flat_map(|frames| {
                frames
                    .iter()
                    .map(|(window, frame)| (window.clone(), *frame))
            })
            .collect()
    }
}

/// `frame` moved, size kept, wholly onto the display in `displays` that shows most of it.
pub(super) fn onto_own_display(frame: Rect, displays: &[Rect], fallback: Rect) -> Rect {
    let display = crate::geometry::display_for_frame(frame, displays, 0).unwrap_or(fallback);
    crate::geometry::onto_displays(frame, &[], display)
}

impl<B: WorkspaceBackend> WorkspaceRuntime<B> {
    /// Record where `workspace`'s strip, laid out with `settings`, now puts tiles past a free
    /// edge, and hand every strip's to the backend's observation.
    pub(super) fn note_strip_overhang(&mut self, workspace: WorkspaceId, settings: &Settings) {
        let engine = self.workspaces.engine(workspace);
        let frames: StripFrames = if engine.tiles_in_view(settings).is_some() {
            engine
                .placements(settings)
                .into_iter()
                .filter(|placement| !settings.output.contains_center(placement.frame))
                .filter_map(|placement| Some((placement.window?, placement.frame)))
                .collect()
        } else {
            StripFrames::new()
        };
        let known = self.strip_overhang.0.get(&workspace);
        if known.map_or(frames.is_empty(), |known| *known == frames) {
            return;
        }
        if frames.is_empty() {
            self.strip_overhang.0.remove(&workspace);
        } else {
            self.strip_overhang.0.insert(workspace, frames);
        }
        let all = self.strip_overhang.all();
        self.backend.strip_frames(&all);
    }

    /// Before a pause, quit or restart: bring every tile still where a strip put it past a free
    /// edge wholly onto its display, by position, so it is in view and observed as any window
    /// at the next launch. Parked tiles are restoration's. Best effort: nothing is persisted
    /// for these, so a failed write leaves the window partly on screen and blocks nothing.
    pub(super) fn bring_strip_overhang_on_screen(&mut self) {
        let records = std::mem::take(&mut self.strip_overhang.0);
        self.backend.strip_frames(&StripFrames::new());
        let Some(outputs) = self.displays.known_outputs().cloned() else {
            return;
        };
        let displays: Vec<Rect> = outputs.frames().collect();
        for (window, placed) in records.into_values().flatten() {
            if self.parked.contains_key(&window) {
                continue;
            }
            let Ok(frame) = self.backend.frame(&window) else {
                continue;
            };
            if !placed_at(frame, placed) {
                continue;
            }
            let target = onto_own_display(frame, &displays, outputs.main().frame);
            let outcome = self.backend.set_position(&window, target);
            log_event!("strip: {window:?} brought on screen to {target:?} ({outcome:?})");
        }
    }
}
