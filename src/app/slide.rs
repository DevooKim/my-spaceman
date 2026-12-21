//! My Spaceman: sliding a Scroll workspace's strip when a command scrolls it, so the columns
//! travel to their new places instead of jumping there.
//!
//! The slide moves windows by position only, between the strip's places before and after the
//! scroll ([`crate::runtime::Engine::strip_placements`]). A column coming into view first takes
//! its size and its starting place at the display's edge while it is still covered, and the
//! frames the layout owns are written once the slide ends ([`WorkspaceRuntime::scroll_after_focus`]).
//! A window in transit keeps at least a sliver on its own display and never crosses onto a
//! neighboring one ([`ScrollingDisplayBounds`]).

use std::{sync::atomic::AtomicBool, time::Duration};

use super::{WorkspaceBackend, runtime::WorkspaceRuntime};
use crate::{PhysicalWindowId, Placement, Rect, macos, motion::ScrollingDisplayBounds};

/// How long a slide takes.
const SLIDE: Duration = Duration::from_millis(180);
/// How long a slide takes when it starts right after another, as while a key repeats.
const SLIDE_REPEATED: Duration = Duration::from_millis(90);
/// A slide starting this soon after the last one ended counts as repeated.
const REPEAT_WINDOW: Duration = Duration::from_millis(150);
/// The time between two positions of a slide.
const FRAME: Duration = Duration::from_millis(8);
/// What stays on the display of a window sliding past a free edge.
const PEEK: i32 = 1;

/// One tile's travel along the strip.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Travel {
    window: PhysicalWindowId,
    from: Rect,
    to: Rect,
    /// The frame it had on the display before the slide, for a tile that was in view.
    waits_at: Option<Rect>,
}

/// A scroll a command asked for, ready to play once its target has focus.
#[derive(Debug)]
pub(super) struct Slide {
    bounds: ScrollingDisplayBounds,
    travels: Vec<Travel>,
}

impl Slide {
    /// Each window's position `progress` (0 to 1) of the way through.
    fn positions(&self, progress: f64) -> Vec<(PhysicalWindowId, (i32, i32))> {
        // Ease out: quick to start, so the key press is answered at once, and gentle to land.
        let eased = 1.0 - (1.0 - progress.clamp(0.0, 1.0)).powi(3);
        let between = |from: i32, to: i32| from + (f64::from(to - from) * eased).round() as i32;
        self.travels
            .iter()
            .map(|travel| {
                let x = between(travel.from.x, travel.to.x);
                (
                    travel.window.clone(),
                    (
                        self.bounds.clamp_column_x(x, travel.to.width, PEEK),
                        between(travel.from.y, travel.to.y),
                    ),
                )
            })
            .collect()
    }
}

impl<B: WorkspaceBackend> WorkspaceRuntime<B> {
    /// Scroll `target`'s strip to it and return the slide that shows the scroll, or None when
    /// focusing `target` scrolls nothing. Columns coming into view are sized and put at their
    /// starting places here, before `target` is raised.
    pub(super) fn prepare_slide(
        &mut self,
        target: &PhysicalWindowId,
        outputs: &macos::DisplayOutputs,
    ) -> Option<Slide> {
        let workspace = self.workspaces.workspace_of(target)?;
        let (output, frames) = self.scroll_frames(workspace, outputs)?;
        let settings = self.layout_settings(workspace, output);
        let engine = self.workspaces.engine_mut(workspace);
        let before = engine.strip_placements(&settings)?;
        let shown_before = engine.tiles_in_view(&settings)?;
        engine.scroll_to(target, settings.scroll_columns);
        let after = engine.strip_placements(&settings)?;
        let shown_after = engine.tiles_in_view(&settings)?;
        if before == after {
            return None;
        }
        let bounds = ScrollingDisplayBounds::new(
            output,
            outputs.displays().iter().map(|display| display.frame),
        );
        let mut travels = Vec::new();
        let mut entering = Vec::new();
        // Tiles out of view before and after, each with the frame it waits at.
        let mut covered = Vec::new();
        let frame_of = |slot| {
            frames
                .iter()
                .find(|placement: &&Placement| placement.slot == slot)
                .map(|placement| placement.frame)
        };
        for to in &after {
            let Some(window) = to.window.clone() else {
                continue;
            };
            let Some(from) = before.iter().find(|placement| placement.slot == to.slot) else {
                continue;
            };
            let (was_shown, is_shown) = (
                shown_before.contains(&to.slot),
                shown_after.contains(&to.slot),
            );
            if !was_shown && !is_shown {
                covered.extend(frame_of(to.slot).map(|frame| (window, frame)));
                continue;
            }
            if !was_shown {
                entering.push(Placement {
                    slot: to.slot,
                    window: Some(window.clone()),
                    frame: Rect {
                        x: bounds.clamp_column_x(from.frame.x, to.frame.width, PEEK),
                        y: from.frame.y,
                        ..to.frame
                    },
                });
            }
            travels.push(Travel {
                window,
                from: from.frame,
                to: to.frame,
                waits_at: was_shown.then(|| frame_of(to.slot)).flatten(),
            });
        }
        // A tile out of view rides under the tile covering it, or the slide would bare it.
        for (window, frame) in covered {
            let cover = travels
                .iter()
                .find(|travel| travel.waits_at == Some(frame))
                .map(|travel| (travel.from, travel.to));
            if let Some((from, to)) = cover {
                travels.push(Travel {
                    window,
                    from,
                    to,
                    waits_at: None,
                });
            }
        }
        if !entering.is_empty() {
            self.backend
                .apply_managed(&entering, &settings, &AtomicBool::new(false));
        }
        Some(Slide { bounds, travels })
    }

    /// Play `slide` on the worker's clock. The windows end at the strip's new places; the
    /// caller then writes the layout's frames, which also sends the columns that left view
    /// behind the focused tile.
    pub(super) fn play_slide(&mut self, slide: &Slide) {
        if slide.travels.is_empty() {
            return;
        }
        let started = self.backend.now();
        let repeated = self
            .last_slide
            .is_some_and(|ended| started.saturating_duration_since(ended) < REPEAT_WINDOW);
        let duration = if repeated { SLIDE_REPEATED } else { SLIDE };
        let frames = (duration.as_millis() / FRAME.as_millis()).max(1) as u32;
        let windows: Vec<_> = slide
            .travels
            .iter()
            .map(|travel| travel.window.clone())
            .collect();
        self.backend.slide_begin(&windows);
        for frame in 1..=frames {
            self.backend
                .slide(&slide.positions(f64::from(frame) / f64::from(frames)));
            if frame < frames {
                self.backend.pause(FRAME);
            }
        }
        self.backend.slide_end();
        self.last_slide = Some(self.backend.now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AppInstanceId;

    fn window(id: u32) -> PhysicalWindowId {
        PhysicalWindowId {
            app: AppInstanceId {
                pid: 1,
                launched_at: 1,
            },
            window_id: id,
        }
    }

    fn rect(x: i32) -> Rect {
        Rect {
            x,
            y: 0,
            width: 600,
            height: 800,
        }
    }

    fn slide(others: &[Rect]) -> Slide {
        let display = Rect {
            x: 0,
            y: 0,
            width: 1200,
            height: 800,
        };
        Slide {
            bounds: ScrollingDisplayBounds::new(display, others.iter().copied()),
            travels: vec![
                Travel {
                    window: window(1),
                    from: rect(0),
                    to: rect(-600),
                    waits_at: None,
                },
                Travel {
                    window: window(2),
                    from: rect(600),
                    to: rect(0),
                    waits_at: None,
                },
                Travel {
                    window: window(3),
                    from: rect(1200),
                    to: rect(600),
                    waits_at: None,
                },
            ],
        }
    }

    fn xs(slide: &Slide, progress: f64) -> Vec<i32> {
        slide
            .positions(progress)
            .into_iter()
            .map(|(_, (x, _))| x)
            .collect()
    }

    #[test]
    fn a_slide_runs_from_the_old_places_to_the_new_keeping_a_sliver_on_the_display() {
        let slide = slide(&[]);
        assert_eq!(xs(&slide, 0.0), [0, 600, 1199]);
        assert_eq!(xs(&slide, 1.0), [-599, 0, 600]);
        let middle = xs(&slide, 0.5);
        assert!(middle[1] < 300, "eases out: {middle:?}");
        assert!(middle[0] < 0 && middle[2] < 1199 && middle[2] > 600);
    }

    #[test]
    fn a_slide_never_crosses_onto_a_neighboring_display() {
        let right = Rect {
            x: 1200,
            y: 0,
            width: 1200,
            height: 800,
        };
        let slide = slide(&[right]);
        // The column coming in waits where it lands; the one leaving still slides off the
        // free left edge.
        assert_eq!(xs(&slide, 0.0), [0, 600, 600]);
        assert_eq!(xs(&slide, 1.0), [-599, 0, 600]);
    }
}
