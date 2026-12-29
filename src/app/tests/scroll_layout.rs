//! My Spaceman: the Scroll layout (`layout = "scroll"`) end to end.

use super::*;

mod strip;

pub(super) fn single_display() -> macos::DisplayOutputs {
    macos::DisplayOutputs::new(vec![macos::DisplayOutput {
        id: "main-id".into(),
        name: "Main".into(),
        frame: rect(0, 0, 1280, 800),
        is_main: true,
    }])
    .unwrap()
}

pub(super) fn observe(
    rt: &mut WorkspaceRuntime<FakeBackend>,
    focused: &crate::PhysicalWindowId,
    windows: &[crate::PhysicalWindowId],
) {
    observe_on(rt, single_display(), focused, windows);
}

/// One cycle on `outputs` that sees `windows`, `focused` focused.
pub(super) fn observe_on(
    rt: &mut WorkspaceRuntime<FakeBackend>,
    outputs: macos::DisplayOutputs,
    focused: &crate::PhysicalWindowId,
    windows: &[crate::PhysicalWindowId],
) {
    for window in windows {
        rt.backend
            .frames
            .entry(window.clone())
            .or_insert_with(|| frame(50));
    }
    let listed: Vec<_> = windows
        .iter()
        .map(|window| (window.clone(), rt.backend.frames[window]))
        .collect();
    rt.backend.focused = Some(focused.clone());
    rt.backend.observation = Some(observation_for_windows(
        "com.example.Test",
        focused,
        &listed,
    ));
    rt.cycle(outputs, &AtomicBool::new(false)).unwrap();
}

#[test]
fn a_strip_shows_two_columns_and_scrolls_to_the_focused_one() {
    let windows = [window(10), window(11), window(12), window(13)];
    let config =
        Config::parse("version = 1\n[settings]\nlayout = \"scroll\"\nscroll_visible_columns = 2\n")
            .unwrap();
    let mut rt = runtime_with_config(FakeBackend::default(), config);
    let left = rect(0, 0, 640, 800);
    let right = rect(640, 0, 640, 800);

    observe(&mut rt, &windows[0], &windows[..1]);
    assert_eq!(rt.backend.frames[&windows[0]], rect(0, 0, 1280, 800));
    observe(&mut rt, &windows[1], &windows[..2]);
    assert_eq!(rt.backend.frames[&windows[0]], left);
    assert_eq!(rt.backend.frames[&windows[1]], right);

    // A third column scrolls the first out of view: it waits behind the focused tile, on screen.
    observe(&mut rt, &windows[2], &windows[..3]);
    assert_eq!(rt.backend.frames[&windows[1]], left);
    assert_eq!(rt.backend.frames[&windows[2]], right);
    assert_eq!(rt.backend.frames[&windows[0]], right);

    observe(&mut rt, &windows[3], &windows);
    assert_eq!(rt.backend.frames[&windows[2]], left);
    assert_eq!(rt.backend.frames[&windows[3]], right);
    assert_eq!(rt.backend.frames[&windows[0]], right);
    assert_eq!(rt.backend.frames[&windows[1]], right);

    // Focus left twice: the first step stays in view, the second scrolls one column.
    let step = |rt: &mut WorkspaceRuntime<FakeBackend>, direction| {
        rt.focus_relative(direction, single_display(), &AtomicBool::new(false))
            .unwrap();
        rt.backend.focused.clone().unwrap()
    };
    assert_eq!(step(&mut rt, Direction::Left), windows[2]);
    observe(&mut rt, &windows[2], &windows);
    assert_eq!(rt.backend.frames[&windows[2]], left);
    assert_eq!(rt.backend.frames[&windows[3]], right);
    assert_eq!(rt.backend.frames[&windows[0]], left);

    assert_eq!(step(&mut rt, Direction::Left), windows[1]);
    observe(&mut rt, &windows[1], &windows);
    assert_eq!(rt.backend.frames[&windows[1]], left);
    assert_eq!(rt.backend.frames[&windows[2]], right);
    assert_eq!(rt.backend.frames[&windows[0]], left);
    assert_eq!(rt.backend.frames[&windows[3]], left);

    // Closing a column in view pulls the next one in.
    rt.backend.frames.remove(&windows[2]);
    observe(
        &mut rt,
        &windows[1],
        &[windows[0].clone(), windows[1].clone(), windows[3].clone()],
    );
    assert_eq!(rt.backend.frames[&windows[1]], left);
    assert_eq!(rt.backend.frames[&windows[3]], right);
    assert_eq!(rt.backend.frames[&windows[0]], left);
}

#[test]
fn moving_down_stacks_into_the_neighboring_column_and_keeps_the_strip() {
    let windows = [window(10), window(11), window(12), window(13)];
    let config =
        Config::parse("version = 1\n[settings]\nlayout = \"scroll\"\nscroll_visible_columns = 2\n")
            .unwrap();
    let mut rt = runtime_with_config(FakeBackend::default(), config);
    for count in 1..=windows.len() {
        observe(&mut rt, &windows[count - 1], &windows[..count]);
    }

    // The last column joins the one to its left: three columns remain, still a strip.
    rt.reorder_focused(Direction::Down, single_display(), &AtomicBool::new(false))
        .unwrap();
    observe(&mut rt, &windows[3], &windows);
    assert_eq!(rt.backend.frames[&windows[1]], rect(0, 0, 640, 800));
    assert_eq!(rt.backend.frames[&windows[2]], rect(640, 0, 640, 400));
    assert_eq!(rt.backend.frames[&windows[3]], rect(640, 400, 640, 400));
    // The column out of view waits behind the focused tile, at its frame.
    assert_eq!(rt.backend.frames[&windows[0]], rect(640, 400, 640, 400));

    // What other features read is where the windows are, never the strip.
    let tiles = rt.navigation_tiles(&single_display());
    assert!(tiles.iter().all(|tile| tile.frame.x >= 0));
    assert!(
        rt.direction_tiles(&single_display(), &windows[3])
            .iter()
            .any(|tile| tile.frame.x < 0)
    );

    // Down again leaves the stack for a column of its own, to the right.
    rt.reorder_focused(Direction::Down, single_display(), &AtomicBool::new(false))
        .unwrap();
    observe(&mut rt, &windows[3], &windows);
    assert_eq!(rt.backend.frames[&windows[2]], rect(0, 0, 640, 800));
    assert_eq!(rt.backend.frames[&windows[3]], rect(640, 0, 640, 800));
}

#[test]
fn a_focus_command_scrolls_at_once_and_writes_the_tiles_in_view_first() {
    let windows = [window(10), window(11), window(12), window(13)];
    let config =
        Config::parse("version = 1\n[settings]\nlayout = \"scroll\"\nscroll_visible_columns = 2\n")
            .unwrap();
    let backend = FakeBackend {
        honors_tolerance: true,
        ..FakeBackend::default()
    };
    let mut rt = runtime_with_config(backend, config);
    for count in 1..=windows.len() {
        observe(&mut rt, &windows[count - 1], &windows[..count]);
    }
    let left = rect(0, 0, 640, 800);
    let right = rect(640, 0, 640, 800);
    let focus_left = |rt: &mut WorkspaceRuntime<FakeBackend>| {
        rt.backend.calls.clear();
        rt.focus_relative(Direction::Left, single_display(), &AtomicBool::new(false))
            .unwrap();
        rt.backend
            .calls
            .iter()
            .filter_map(|call| match call {
                BackendCall::Focus(window) => Some((window.window_id, None)),
                BackendCall::Apply(window, frame) => Some((window.window_id, Some(*frame))),
                _ => None,
            })
            .collect::<Vec<_>>()
    };

    // Within the view only the columns out of view move, to behind the newly focused tile.
    assert_eq!(
        focus_left(&mut rt),
        [(12, None), (10, Some(left)), (11, Some(left))]
    );

    // Past the edge the strip scrolls with the command, no cycle between: the column coming
    // in waits at the display's edge before it is raised, the strip slides into place, and
    // only then does the column leaving view go behind the focused tile.
    assert_eq!(
        focus_left(&mut rt),
        [
            (11, Some(rect(-639, 0, 640, 800))),
            (11, None),
            (10, Some(left)),
            (13, Some(left))
        ]
    );
    // The first tile, out of view throughout, rode under the tile covering it.
    let slid_to = |window: &crate::PhysicalWindowId| {
        rt.backend
            .slides
            .iter()
            .rev()
            .find(|(slid, _)| slid == window)
            .map(|(_, position)| *position)
    };
    assert_eq!(slid_to(&windows[0]), Some((640, 0)));
    assert_eq!(slid_to(&windows[0]), slid_to(&windows[2]));
    assert_eq!(rt.backend.frames[&windows[1]], left);
    assert_eq!(rt.backend.frames[&windows[2]], right);
    assert_eq!(rt.backend.frames[&windows[0]], left);
    assert_eq!(rt.backend.frames[&windows[3]], left);
}

#[test]
fn a_focus_command_that_scrolls_slides_the_strip_to_its_new_places() {
    let windows = [window(10), window(11), window(12)];
    let config =
        Config::parse("version = 1\n[settings]\nlayout = \"scroll\"\nscroll_visible_columns = 2\n")
            .unwrap();
    let mut rt = runtime_with_config(FakeBackend::default(), config);
    for shown in 1..=windows.len() {
        observe(&mut rt, &windows[shown - 1], &windows[..shown]);
    }
    let last = |rt: &WorkspaceRuntime<FakeBackend>, window: &crate::PhysicalWindowId| {
        rt.backend
            .slides
            .iter()
            .rev()
            .find(|(slid, _)| slid == window)
            .map(|(_, position)| *position)
    };

    // The second and third columns share the display: focusing the second scrolls nothing.
    rt.focus_relative(Direction::Left, single_display(), &AtomicBool::new(false))
        .unwrap();
    assert!(rt.backend.slides.is_empty());

    // Focusing the first scrolls one column: it comes in from the left edge as the second
    // moves right and the third leaves past the right edge, a sliver still on the display.
    rt.focus_relative(Direction::Left, single_display(), &AtomicBool::new(false))
        .unwrap();
    assert_eq!(rt.backend.focused.as_ref(), Some(&windows[0]));
    let first = rt
        .backend
        .slides
        .iter()
        .find(|(slid, _)| slid == &windows[0])
        .map(|(_, position)| *position)
        .unwrap();
    assert!(first.0 < 0 && first.0 > -640, "{first:?}");
    assert_eq!(last(&rt, &windows[0]), Some((0, 0)));
    assert_eq!(last(&rt, &windows[1]), Some((640, 0)));
    assert_eq!(last(&rt, &windows[2]), Some((1279, 0)));
    // The layout's frames follow the slide: the column out of view waits behind the focused tile.
    assert_eq!(rt.backend.frames[&windows[0]], rect(0, 0, 640, 800));
    assert_eq!(rt.backend.frames[&windows[1]], rect(640, 0, 640, 800));
    assert_eq!(rt.backend.frames[&windows[2]], rect(0, 0, 640, 800));
}
