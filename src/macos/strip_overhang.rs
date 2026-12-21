//! My Spaceman (MY-139): windows a Scroll strip put past a free display edge, their center off
//! every display. Observation drops a window whose center is off screen; one found where the
//! strip put it is a tile of its workspace instead. Only the worker sets these frames.

use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
};

use crate::{PhysicalWindowId, Rect};

/// How far, in points, a window may sit from where the strip put it and still count as there.
const TOLERANCE: i32 = 4;

/// The frames a Scroll strip asks for whose window's center lies off its display, by window.
pub type StripFrames = HashMap<PhysicalWindowId, Rect>;

static PLACED: LazyLock<Mutex<StripFrames>> = LazyLock::new(Mutex::default);

/// Whether `window`, now at `frame`, is where the strip put it: at one of `frames`.
#[must_use]
pub fn placed_by_strip(frames: &StripFrames, window: &PhysicalWindowId, frame: Rect) -> bool {
    frames
        .get(window)
        .is_some_and(|&placed| placed_at(frame, placed))
}

/// Whether a window at `frame` is at `placed`, its size aside (a window refusing its width
/// grows past it).
#[must_use]
pub const fn placed_at(frame: Rect, placed: Rect) -> bool {
    frame.position_approximately_equals(placed, TOLERANCE)
}

/// Take `frames` as where the strips now put windows past a free edge.
pub fn set_strip_frames(frames: StripFrames) {
    if let Ok(mut placed) = PLACED.lock() {
        *placed = frames;
    }
}

/// [`placed_by_strip`] against the frames last set.
pub(super) fn placed(window: &PhysicalWindowId, frame: Rect) -> bool {
    PLACED
        .lock()
        .is_ok_and(|placed| placed_by_strip(&placed, window, frame))
}
