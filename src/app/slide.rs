//! My Spaceman: sliding a Scroll workspace's strip whenever its windows change place on the
//! display (MY-135, MY-139), so the columns travel to their new places instead of jumping
//! there: a focus command, a width change, a column move, consume or expel, a centering, a
//! restack, and a cycle's scroll after a click, `Command+Tab`, or a window opening or closing.
//!
//! The slide moves windows by position only, between the strip's places before the change
//! ([`StripShot`]) and after it ([`crate::runtime::Engine::strip_placements`]). Sizes are written
//! around it ([`WorkspaceRuntime::slide_since`]), and the frames the layout owns are written once
//! the slide ends. A window in transit keeps at least a sliver on its own display and never
//! crosses onto a neighboring one ([`ScrollingDisplayBounds`]), nor over a pinned column
//! (MY-147). `scroll_animation = false` writes every change at once.

use std::{
    collections::{HashMap, HashSet},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

use super::{WorkspaceBackend, runtime::WorkspaceRuntime};
use crate::{
    PhysicalWindowId, Placement, Rect, SlotId, WorkspaceId, column_command::Side, macos,
    macos::strip_overhang::placed_at, motion::ScrollingDisplayBounds, runtime::PinnedColumn,
};

/// How long a slide takes.
const SLIDE: Duration = Duration::from_millis(180);
/// How long a slide takes when something waits for it: the next one, as while a key repeats, or
/// the keyboard ([`WorkspaceBackend::focus_under`]).
const SLIDE_BRIEF: Duration = Duration::from_millis(90);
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
    /// Whether it is in the pinned column, which the strip's bounds do not hold.
    pinned: bool,
}

/// A change of a strip's places, ready to play.
#[derive(Debug)]
pub(super) struct Slide {
    /// Where the strip's windows may be on the way.
    bounds: ScrollingDisplayBounds,
    travels: Vec<Travel>,
}

/// What of `display` a strip slides in, given the pinned column beside it before and after.
/// While the same one stays pinned that is what it leaves. As one is pinned or unpinned it
/// changes places with the others, so they slide across the whole display.
fn strip_bounds(
    display: ScrollingDisplayBounds,
    before: Option<&PinnedColumn>,
    after: Option<&PinnedColumn>,
) -> ScrollingDisplayBounds {
    let (Some(before), Some(after)) = (before, after) else {
        return display;
    };
    if before.side != after.side || before.tiles != after.tiles {
        return display;
    }
    let frame = display.frame;
    match after.side {
        Side::Left => {
            let x = before.edge.min(after.edge);
            ScrollingDisplayBounds {
                frame: Rect {
                    x,
                    width: frame.x + frame.width - x,
                    ..frame
                },
                adjacent_left: true,
                ..display
            }
        }
        Side::Right => ScrollingDisplayBounds {
            frame: Rect {
                width: before.edge.max(after.edge) - frame.x,
                ..frame
            },
            adjacent_right: true,
            ..display
        },
    }
}

impl Slide {
    /// Whether `window` comes into view already in its place, as a column does from the side of
    /// a pinned one or of a neighboring display: only the windows sliding off it show the
    /// change, so it is raised after them (MY-149).
    pub(super) fn uncovers(&self, window: &PhysicalWindowId) -> bool {
        let place = |progress| {
            self.positions(progress)
                .into_iter()
                .find_map(|(moving, position)| (moving == *window).then_some(position))
        };
        place(0.0).is_some_and(|start| place(1.0) == Some(start))
    }

    /// Each window's position `progress` (0 to 1) of the way through.
    fn positions(&self, progress: f64) -> Vec<(PhysicalWindowId, (i32, i32))> {
        // Ease out: quick to start, so the key press is answered at once, and gentle to land.
        let eased = 1.0 - (1.0 - progress.clamp(0.0, 1.0)).powi(3);
        let between = |from: i32, to: i32| from + (f64::from(to - from) * eased).round() as i32;
        self.travels
            .iter()
            .map(|travel| {
                let mut x = between(travel.from.x, travel.to.x);
                if !travel.pinned {
                    x = self.bounds.clamp_column_x(x, travel.to.width, PEEK);
                }
                (
                    travel.window.clone(),
                    (x, between(travel.from.y, travel.to.y)),
                )
            })
            .collect()
    }
}

/// A Scroll strip as it stood before a change, to slide from once the change is made.
#[derive(Debug)]
pub(super) struct StripShot {
    workspace: WorkspaceId,
    output: Rect,
    /// Each tile's place on the strip.
    strip: Vec<Placement>,
    /// The tiles whose columns showed.
    shown: HashSet<SlotId>,
    /// Each tile's frame on the display.
    frames: Vec<Placement>,
    pinned: Option<PinnedColumn>,
}

impl<B: WorkspaceBackend> WorkspaceRuntime<B> {
    /// `workspace`'s strip on `output` as it stands. None unless it is a Scroll strip that
    /// slides (`scroll_animation`).
    pub(super) fn strip_shot(&self, workspace: WorkspaceId, output: Rect) -> Option<StripShot> {
        if self.config.layout_for(workspace) != crate::config::LayoutMode::Scroll
            || self.workspaces.deck(workspace).is_monocle()
        {
            return None;
        }
        let settings = self.layout_settings(workspace, output);
        if !settings.scroll.animate {
            return None;
        }
        let engine = self.workspaces.engine(workspace);
        Some(StripShot {
            workspace,
            output,
            strip: engine.strip_placements(&settings)?,
            shown: engine.tiles_in_view(&settings)?,
            frames: engine.placements(&settings),
            pinned: engine.pinned_column(&settings),
        })
    }

    /// [`Self::strip_shot`] of `workspace` on the display showing it.
    pub(super) fn strip_shot_on(
        &self,
        workspace: WorkspaceId,
        outputs: &macos::DisplayOutputs,
    ) -> Option<StripShot> {
        let output = self
            .visible_workspaces(outputs)
            .into_iter()
            .find(|resolved| resolved.workspace == workspace)?
            .output;
        self.strip_shot(workspace, output)
    }

    /// Scroll `target`'s strip to it and return the slide that shows the scroll, or None when
    /// focusing `target` scrolls nothing. Columns coming into view are sized and put at their
    /// starting places here, before `target` is raised.
    pub(super) fn prepare_slide(
        &mut self,
        target: &PhysicalWindowId,
        outputs: &macos::DisplayOutputs,
    ) -> Option<Slide> {
        let workspace = self.workspaces.workspace_of(target)?;
        let shot = self.strip_shot_on(workspace, outputs)?;
        let settings = self.layout_settings(workspace, shot.output);
        self.workspaces
            .engine_mut(workspace)
            .scroll_to(target, &settings);
        self.slide_since(&shot, None)
    }

    /// After a command changed the strip `shot` was taken of, slide its windows to their new
    /// places. The caller then writes the layout's frames.
    pub(super) fn slide_strip(&mut self, shot: Option<StripShot>, cancelled: &AtomicBool) {
        if let Some(slide) = shot.and_then(|shot| self.slide_since(&shot, None)) {
            self.play_slide(&slide, false, cancelled);
        }
    }

    /// After a cycle changed the strip `shot` was taken of, slide the windows `observed` where
    /// `shot` had them to their new places. Returns the windows that moved.
    pub(super) fn slide_strip_seen(
        &mut self,
        shot: &StripShot,
        observed: &HashMap<PhysicalWindowId, Rect>,
        cancelled: &AtomicBool,
    ) -> HashSet<PhysicalWindowId> {
        let Some(slide) = self.slide_since(shot, Some(observed)) else {
            return HashSet::new();
        };
        self.play_slide(&slide, false, cancelled);
        slide
            .travels
            .into_iter()
            .map(|travel| travel.window)
            .collect()
    }

    /// The slide from `shot` to the strip as it stands now, or None when no window changes
    /// place. With `observed` (the frames a cycle just read), a tile in view that is not where
    /// `shot` had it does not slide.
    ///
    /// Before the slide, a column coming into view takes its size and its starting place at
    /// the display's edge while still covered, and a window that grows takes its larger size
    /// where it stands, so it covers both where it was and where it goes and the slide bares no
    /// desktop. A window that shrinks keeps its size until the layout's frames are written
    /// after the slide.
    pub(super) fn slide_since(
        &mut self,
        shot: &StripShot,
        observed: Option<&HashMap<PhysicalWindowId, Rect>>,
    ) -> Option<Slide> {
        let settings = self.layout_settings(shot.workspace, shot.output);
        let engine = self.workspaces.engine(shot.workspace);
        let after = engine.strip_placements(&settings)?;
        let shown_after = engine.tiles_in_view(&settings)?;
        if shot.strip == after && shot.shown == shown_after {
            return None;
        }
        let pinned = engine.pinned_column(&settings);
        let bounds = strip_bounds(
            ScrollingDisplayBounds {
                frame: shot.output,
                adjacent_left: settings.scroll.shared_left,
                adjacent_right: settings.scroll.shared_right,
            },
            shot.pinned.as_ref(),
            pinned.as_ref(),
        );
        let is_pinned = |slot| {
            pinned
                .as_ref()
                .is_some_and(|pinned| pinned.tiles.contains(&slot))
        };
        let frame_of = |slot| {
            shot.frames
                .iter()
                .find(|placement: &&Placement| placement.slot == slot)
                .map(|placement| placement.frame)
        };
        let mut travels = Vec::new();
        let mut written = Vec::new();
        // Tiles out of view before and after, each with the frame it waits at.
        let mut covered = Vec::new();
        for to in &after {
            let Some(window) = to.window.clone() else {
                continue;
            };
            let Some(from) = shot.strip.iter().find(|from| from.slot == to.slot) else {
                continue;
            };
            let was_shown = shot.shown.contains(&to.slot);
            if !was_shown && !shown_after.contains(&to.slot) {
                covered.extend(frame_of(to.slot).map(|frame| (window, frame)));
                continue;
            }
            let moved = was_shown
                && observed.is_some_and(|observed| {
                    observed
                        .get(&window)
                        .is_none_or(|&frame| !placed_at(frame, from.frame))
                });
            if moved {
                continue;
            }
            let start = if was_shown {
                Rect {
                    width: from.frame.width.max(to.frame.width),
                    height: from.frame.height.max(to.frame.height),
                    ..from.frame
                }
            } else {
                Rect {
                    x: bounds.clamp_column_x(from.frame.x, to.frame.width, PEEK),
                    y: from.frame.y,
                    ..to.frame
                }
            };
            if start != from.frame {
                written.push(Placement {
                    slot: to.slot,
                    window: Some(window.clone()),
                    frame: start,
                });
            }
            travels.push(Travel {
                window,
                from: from.frame,
                to: to.frame,
                waits_at: was_shown.then(|| frame_of(to.slot)).flatten(),
                pinned: is_pinned(to.slot),
            });
        }
        if travels
            .iter()
            .all(|travel| (travel.from.x, travel.from.y) == (travel.to.x, travel.to.y))
        {
            return None;
        }
        // A tile out of view rides under the tile covering it, or the slide would bare it.
        for (window, frame) in covered {
            let cover = travels
                .iter()
                .find(|travel| travel.waits_at == Some(frame))
                .map(|travel| (travel.from, travel.to, travel.pinned));
            if let Some((from, to, pinned)) = cover {
                travels.push(Travel {
                    window,
                    from,
                    to,
                    waits_at: None,
                    pinned,
                });
            }
        }
        if !written.is_empty() {
            self.backend
                .apply_managed(&written, &settings, &AtomicBool::new(false));
        }
        Some(Slide { bounds, travels })
    }

    /// Play `slide` on the worker's clock, stopping where it is once `cancelled` is raised (a
    /// pause or quit never waits for it). The windows end at the strip's new places; the
    /// caller then writes the layout's frames, which also sends the columns that left view
    /// behind the focused tile.
    pub(super) fn play_slide(&mut self, slide: &Slide, brief: bool, cancelled: &AtomicBool) {
        if slide.travels.is_empty() {
            return;
        }
        let started = self.backend.now();
        let repeated = self
            .last_slide
            .is_some_and(|ended| started.saturating_duration_since(ended) < REPEAT_WINDOW);
        let duration = if brief || repeated {
            SLIDE_BRIEF
        } else {
            SLIDE
        };
        let frames = (duration.as_millis() / FRAME.as_millis()).max(1) as u32;
        let windows: Vec<_> = slide
            .travels
            .iter()
            .map(|travel| travel.window.clone())
            .collect();
        self.backend.slide_begin(&windows);
        for frame in 1..=frames {
            if cancelled.load(Ordering::Acquire) {
                break;
            }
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
                    pinned: false,
                },
                Travel {
                    window: window(2),
                    from: rect(600),
                    to: rect(0),
                    waits_at: None,
                    pinned: false,
                },
                Travel {
                    window: window(3),
                    from: rect(1200),
                    to: rect(600),
                    waits_at: None,
                    pinned: false,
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
        assert!(!slide.uncovers(&window(3)));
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
        assert!(slide.uncovers(&window(3)) && !slide.uncovers(&window(2)));
    }
}
