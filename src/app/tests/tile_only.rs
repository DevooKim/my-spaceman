//! My Spaceman: `[[workspace_settings]] tile_only`.

use super::*;

fn app_window(pid: i32, window_id: u32) -> crate::PhysicalWindowId {
    crate::PhysicalWindowId {
        app: AppInstanceId {
            pid,
            launched_at: 1,
        },
        window_id,
    }
}

fn app(id: &crate::PhysicalWindowId, bundle_id: &str, frame: crate::Rect) -> crate::AppObservation {
    crate::AppObservation::Complete {
        app: crate::ObservedApplication {
            id: id.app.clone(),
            bundle_id: bundle_id.into(),
        },
        focused: Some(id.clone()),
        windows: vec![crate::ObservedWindow {
            id: id.clone(),
            frame,
            resizable: true,
            title: None,
            document: None,
        }],
    }
}

#[test]
fn only_listed_apps_tile_on_a_tile_only_workspace() {
    let cancelled = AtomicBool::new(false);
    let listed = app_window(1, 10);
    let other = app_window(2, 20);
    let ruled = app_window(3, 30);
    let native = rect(180, 120, 480, 360);

    let mut backend = FakeBackend::default();
    for window in [&listed, &other, &ruled] {
        backend.frames.insert(window.clone(), native);
    }
    backend.focused = Some(other.clone());
    backend.frontmost = Some(other.app.clone());
    backend.observation = Some(crate::NativeObservation {
        cycle: 1,
        mouse_down: false,
        applications: vec![
            app(&listed, "com.example.Listed", native),
            app(&other, "com.example.Other", native),
            app(&ruled, "com.example.Ruled", native),
        ],
    });
    let mut rt = runtime(backend);
    // An explicit tile rule still wins over the list, as it does over `float_new_windows`.
    rt.config = Config::parse(
        "version = 1\n\
         [[rules]]\nbundle_id = \"com.example.Ruled\"\naction = \"tile\"\n\
         [[workspace_settings]]\nworkspace = 1\ntile_only = [\"com.example.listed\"]\n",
    )
    .unwrap();

    rt.cycle(outputs(), &cancelled).unwrap();
    assert_eq!(rt.workspaces.workspace_of(&listed), Some(WorkspaceId::ONE));
    assert_eq!(rt.workspaces.workspace_of(&ruled), Some(WorkspaceId::ONE));
    assert_eq!(rt.workspaces.workspace_of(&other), None);
    assert_eq!(
        rt.workspaces.floating_workspace_of(&other),
        Some(WorkspaceId::ONE)
    );
    assert_eq!(rt.backend.frames[&other], native);

    // It stays a float on later cycles.
    rt.cycle(outputs(), &cancelled).unwrap();
    assert_eq!(
        rt.workspaces.floating_workspace_of(&other),
        Some(WorkspaceId::ONE)
    );
}

#[test]
fn other_workspaces_tile_every_app() {
    let cancelled = AtomicBool::new(false);
    let other = app_window(2, 20);
    let native = rect(180, 120, 480, 360);
    let mut backend = FakeBackend::default();
    backend.frames.insert(other.clone(), native);
    backend.focused = Some(other.clone());
    backend.frontmost = Some(other.app.clone());
    backend.observation = Some(crate::NativeObservation {
        cycle: 1,
        mouse_down: false,
        applications: vec![app(&other, "com.example.Other", native)],
    });
    let mut rt = runtime(backend);
    rt.config = Config::parse(
        "version = 1\n[[workspace_settings]]\nworkspace = 2\ntile_only = [\"com.example.Listed\"]\n",
    )
    .unwrap();
    rt.cycle(outputs(), &cancelled).unwrap();
    assert_eq!(rt.workspaces.workspace_of(&other), Some(WorkspaceId::ONE));
}
