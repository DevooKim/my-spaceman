//! My Spaceman (MY-143): the window server's windows, without describing all of them every time.
//!
//! `CGWindowListCopyWindowInfo` describes every window of the session, about 5 µs each, and each
//! cycle and workspace switch reads the list. macOS's input source indicator
//! (`CursorUIViewService`) can keep thousands of hidden windows: 4,005 on one desk Mac, where a
//! copy took 21 ms. Listing the window IDs takes 0.3 ms and describing a window by its ID gives
//! the same answer, so a hoard like that is described once and every other window each time.

use std::{
    collections::{HashMap, HashSet},
    ffi::c_void,
    ptr,
    sync::{LazyLock, Mutex, PoisonError},
};

use objc2_app_kit::{NSApplicationActivationPolicy, NSRunningApplication};
use objc2_core_foundation::{CFArray, CFDictionary, CFIndex};
use objc2_core_graphics::{
    CGWindowID, CGWindowListCreate, CGWindowListCreateDescriptionFromArray, CGWindowListOption,
};

use super::ax::{
    WindowServerWindow, cf_array_items, window_server_alpha, window_server_bounds,
    window_server_entry,
};

/// A background process with more hidden windows than this hoards them.
const HOARD: usize = 64;

/// A window on any layer, as the window server describes it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ListedWindow {
    pub(super) window: WindowServerWindow,
    pub(super) alpha: f64,
}

/// Hidden windows of the processes that hoard them, as first described.
#[derive(Default)]
struct Hoards(HashMap<CGWindowID, ListedWindow>);

static HOARDS: LazyLock<Mutex<Hoards>> = LazyLock::new(Mutex::default);

/// Every window of the session, on screen or not, except the desktop's own.
pub(super) fn all_windows() -> Option<Vec<ListedWindow>> {
    let ids = window_ids(CGWindowListOption::OptionAll)?;
    let onscreen = window_ids(CGWindowListOption::OptionOnScreenOnly)?
        .into_iter()
        .collect();
    let mut hoards = HOARDS.lock().unwrap_or_else(PoisonError::into_inner);
    hoards.list(&ids, &onscreen, describe, is_background)
}

/// The window `id`, on screen or not.
pub(super) fn window(id: CGWindowID) -> Option<ListedWindow> {
    describe(&[id])?.pop()
}

impl Hoards {
    /// The windows `ids`, asking `describe` for each one that is not a remembered hidden window.
    /// One that comes on screen is forgotten, and hidden again it is described every time unless
    /// more than [`HOARD`] of its process hid with it, so a layout reads no remembered frame.
    fn list(
        &mut self,
        ids: &[CGWindowID],
        onscreen: &HashSet<CGWindowID>,
        describe: impl FnOnce(&[CGWindowID]) -> Option<Vec<ListedWindow>>,
        is_background: impl Fn(i32) -> bool,
    ) -> Option<Vec<ListedWindow>> {
        let asked: Vec<_> = ids
            .iter()
            .copied()
            .filter(|id| onscreen.contains(id) || !self.0.contains_key(id))
            .collect();
        if ids.len() - asked.len() < self.0.len() {
            // Some closed or came on screen.
            let ids: HashSet<_> = ids.iter().collect();
            self.0
                .retain(|id, _| ids.contains(id) && !onscreen.contains(id));
        }
        let described = describe(&asked)?;
        let mut windows: Vec<_> = self.0.values().copied().collect();
        let hidden = || {
            described
                .iter()
                .filter(|listed| !onscreen.contains(&listed.window.id))
        };
        let mut hoarders = HashMap::<i32, usize>::new();
        for listed in hidden() {
            *hoarders.entry(listed.window.pid).or_default() += 1;
        }
        hoarders.retain(|pid, count| *count > HOARD && is_background(*pid));
        if !hoarders.is_empty() {
            self.0.extend(
                hidden()
                    .filter(|listed| hoarders.contains_key(&listed.window.pid))
                    .map(|listed| (listed.window.id, *listed)),
            );
        }
        windows.extend(described);
        Some(windows)
    }
}

fn window_ids(option: CGWindowListOption) -> Option<Vec<CGWindowID>> {
    let list = CGWindowListCreate(option | CGWindowListOption::ExcludeDesktopElements, 0)?;
    Some(
        (0..list.count())
            .filter_map(|index| {
                // SAFETY: `index` is within `0..list.count()`.
                let id = unsafe { list.value_at_index(index) };
                // The list holds the window IDs themselves in place of pointers.
                CGWindowID::try_from(id.addr()).ok()
            })
            .collect(),
    )
}

/// Leaves out the windows of `ids` that are gone.
fn describe(ids: &[CGWindowID]) -> Option<Vec<ListedWindow>> {
    if ids.is_empty() {
        return Some(Vec::new());
    }
    let mut values: Vec<*const c_void> = ids
        .iter()
        .map(|id| ptr::without_provenance(*id as usize))
        .collect();
    let count = CFIndex::try_from(values.len()).ok()?;
    // SAFETY: `values` holds `count` entries, which the array copies. They are window IDs, not
    // objects, so it gets no callbacks to retain them with.
    let ids = unsafe { CFArray::new(None, values.as_mut_ptr(), count, ptr::null()) }?;
    // SAFETY: `ids` holds `CGWindowID`s, as this function requires.
    let descriptions = unsafe { CGWindowListCreateDescriptionFromArray(Some(&ids)) }?;
    Some(
        cf_array_items::<CFDictionary>(&descriptions)
            .filter_map(|entry| {
                let (pid, id, layer) = window_server_entry(entry)?;
                Some(ListedWindow {
                    window: WindowServerWindow {
                        pid,
                        id,
                        layer,
                        frame: window_server_bounds(entry)?,
                    },
                    alpha: window_server_alpha(entry),
                })
            })
            .collect(),
    )
}

/// Whether `pid` is an XPC service or another process that never shows in the Dock or `⌘Tab`.
fn is_background(pid: i32) -> bool {
    NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
        .is_none_or(|app| app.activationPolicy() == NSApplicationActivationPolicy::Prohibited)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Rect;

    const HOARDER: i32 = 7;
    const APP: i32 = 8;
    /// The app's first window ID.
    const APP_WINDOW: CGWindowID = 10_000;

    /// A session whose windows are at `x`, recording which IDs each listing describes.
    struct Session {
        hoards: Hoards,
        windows: Vec<(CGWindowID, i32)>,
        onscreen: HashSet<CGWindowID>,
        x: i32,
    }

    impl Session {
        fn new(hoarded: u32, app: u32) -> Self {
            let hoard = (0..hoarded).map(|id| (id, HOARDER));
            let app = (0..app).map(|id| (APP_WINDOW + id, APP));
            Self {
                hoards: Hoards::default(),
                windows: hoard.chain(app).collect(),
                onscreen: HashSet::new(),
                x: 0,
            }
        }

        /// The listed windows' `x` by ID, and how many windows were described for it.
        fn list(&mut self) -> (HashMap<CGWindowID, i32>, usize) {
            let mut described = 0;
            let ids: Vec<_> = self.windows.iter().map(|(id, _)| *id).collect();
            let owners: HashMap<_, _> = self.windows.iter().copied().collect();
            let listed = self
                .hoards
                .list(
                    &ids,
                    &self.onscreen,
                    |asked| {
                        described = asked.len();
                        Some(asked.iter().map(|id| at(*id, owners[id], self.x)).collect())
                    },
                    |pid| pid == HOARDER,
                )
                .unwrap();
            assert_eq!(listed.len(), ids.len(), "each window once");
            let frames = listed
                .iter()
                .map(|listed| (listed.window.id, listed.window.frame.x))
                .collect();
            (frames, described)
        }
    }

    fn at(id: CGWindowID, pid: i32, x: i32) -> ListedWindow {
        ListedWindow {
            window: WindowServerWindow {
                pid,
                id,
                layer: 0,
                frame: Rect {
                    x,
                    y: 0,
                    width: 100,
                    height: 100,
                },
            },
            alpha: 1.0,
        }
    }

    #[test]
    fn a_background_hoard_is_described_once_and_still_listed() {
        let mut session = Session::new(4_000, 200);
        assert_eq!(session.list().1, 4_200);
        session.x = 50;
        let (frames, described) = session.list();
        assert_eq!(described, 200, "every window of an app, however many");
        assert_eq!(frames.len(), 4_200);
        assert!((APP_WINDOW..APP_WINDOW + 200).all(|id| frames[&id] == 50));
    }

    #[test]
    fn a_hoarded_window_on_screen_is_described_again() {
        let mut session = Session::new(100, 1);
        session.list();
        session.x = 50;
        session.onscreen.insert(3);
        assert_eq!(session.list().0[&3], 50);
        // Hidden again, it is one window of its process like any other.
        session.x = 90;
        session.onscreen.clear();
        assert_eq!(session.list().0[&3], 90);
    }

    #[test]
    fn a_closed_window_leaves_the_hoard() {
        let mut session = Session::new(100, 1);
        session.list();
        session.windows.retain(|(id, _)| *id != 3);
        assert!(!session.list().0.contains_key(&3));
        assert_eq!(session.hoards.0.len(), 99);
    }

    #[test]
    fn a_few_hidden_windows_are_no_hoard() {
        let mut session = Session::new(HOARD as u32, 1);
        session.list();
        session.x = 50;
        assert!(session.list().0.values().all(|x| *x == 50));
    }
}
