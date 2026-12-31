# Spaceman Contributor Guide

This file is the engineering contract for Spaceman. `README.md` and `docs/` describe current user behavior.

## My Spaceman Fork

- This repository is My Spaceman, a personal fork; see [fork/README.md](fork/README.md). Upstream does not take PRs.
  Work is tracked in Linear project `my-spaceman` (P-MY-12); name the issue (`MY-127`) in branch, PR title, and PR body.
- This fork is written in Blood; upstream is written in Rust. `git merge upstream/dev` no longer applies to code:
  port upstream fixes by hand, with their tests, into the `.blood` file that sits where the `.rs` file does
  ([fork/README.md](fork/README.md#updating-from-upstream)).
- Keep fork changes small and marked, so a port can tell them from upstream's: identity in `src/fork.blood` and
  `scripts/build-app.sh`, never in `app/Info.plist`. Mark fork-only config keys, docs, and comments with
  `My Spaceman`, and put new fork code in its own files (`src/config/float_size.blood`) where possible.
- Bump `fork/VERSION` and add a `fork/CHANGELOG.md` entry in every PR that changes behavior, plus a user-facing
  Korean entry in `fork/RELEASE_NOTES.ko.md`, which Settings shows, then run `scripts/stamp-version` and
  `scripts/stamp-release-notes`. Upstream's version (`app/Info.plist`) changes only when its changes are ported.
- Build and install: `scripts/install-app.sh` builds, signs with the self-signed `my-spaceman Dev` identity in the
  login keychain, installs `/Applications/My Spaceman.app` (bundle ID `io.devookim.MySpaceman`), links
  `~/.local/bin/spaceman`, restores every window before swapping, and deletes the bundle it built; with `--bundle`,
  delete that one yourself, or Spotlight shows two apps. There is no Developer ID certificate or full
  Xcode here. The stable identity keeps Accessibility granted across builds; never sign the installed app ad hoc
  (`SPACEMAN_CODESIGN_IDENTITY=-`), which loses the grant. Check `spaceman ctl status` for `"mode":"automatic"`.
- Use Blood 0.0.28, which `workspace.blood` pins: `scripts/install-blood` installs it into `~/.blood`, and
  `scripts/blood` runs it (`scripts/blood check`, `test`, `lint`, `build`). `blood guide` is the language reference;
  `blood guide traps` first. The app needs macOS 14.4, the oldest Blood's runtime starts on.
- My Spaceman shares upstream's state and config paths and quits at launch while upstream (`anomaly.spaceman`) runs.
  Never run both, and never delete `parked-windows.json` when switching between them.
- Upstream-only workflow below (Developer ID releases, `changelog/`, the `dev` updater LaunchAgent, Homebrew) does
  not apply to this fork.

## Working Here

- Agents merge their own Spaceman PRs and redeploy without asking.
- CI's macOS checks run only on dispatch and tags; run `scripts/check` locally before merging and say so in the PR.
- Installed builds follow `dev`: LaunchAgent `anomaly.spaceman.updater` (`scripts/install-updater`, log
  `~/.local/share/spaceman/updater.log`) builds merged `dev` once pushes settle and installs after 2 min of input idle.
  `scripts/dev` rebuilds and reinstalls on save.
- Release notes live in `changelog/<version>.md` (`date`/`summary` frontmatter, then `## Major`, `## Improvements`,
  `## Fixes`). `.github/workflows/release.yml` signs, notarizes, and publishes (`.github/` requires CODEOWNERS review);
  see [docs/releasing.md](docs/releasing.md).
- Bundle ID is `anomaly.spaceman` (`com.kitlangton.spaceman` through 0.3.0); state and config paths
  (`~/Library/Application Support/Spaceman`, `~/.config/spaceman`) are bundle-independent.
- Code shape: keep Blood files under 800 lines (1,500 hard cap, 1,000 for test files; `scripts/file-size.sh`) and move
  prefix families (`x.blood` + 2+ `x_*.blood`, or 3+ `x_*.blood`) into `x/` (`scripts/folder-shape.sh`). Tests go in
  `x_tests.blood` beside `x.blood`, in the same namespace.

## Architecture

- Two packages: `spaceman` (`src/`, library, reconciler, runtime, CLI, and `control.sock` client/server; program
  `spaceman`) and `spaceman.agent` (`agent/src/`, single-process host on Blood's `ui` for Settings, Setup Tour,
  non-activating Workspace HUD, `⌘Tab` Desk Switcher, Window Overlay, and `--playground` scenes; program
  `spaceman-agent`). Files share the namespace of their top folder (`src/app/runtime.blood` is in `spaceman.app`). The
  root `package.blood` names `spaceman.main` as the program; `blood build` refuses it otherwise.
- Effects are services: a function lists what it reaches in `needs { … }` (`std.sys.Clock`, `std.sys.Fs`,
  `spaceman.Log`, `spaceman.app.WorkspaceBackend`), the two `main`s provide the real layers, and tests provide fakes.
  Never reach the clock, files, or processes past them.
- Settings UI uses the token and ratchet system in `agent/src/controls/` and `scripts/design-tokens.sh`; follow
  [docs/design-system.md](docs/design-system.md) and render scenes with `scripts/snap-set.sh` before and after UI
  changes.
- Main thread owns AppKit and `ui` windows, the status item, `InputSupervisor` (`src/input_supervisor.blood`), and
  geometry-based pointer/gesture tracking. Never make synchronous AX calls on the main thread.
- Worker thread owns `WorkspaceRuntime` (`src/app/runtime.blood`), reading time only through `WorkspaceBackend.now` so
  fake-backend tests (`src/app/tests/`) step deterministically. Untiled windows have one `Residency`
  (`src/workspace/residency.blood`: floating or Scratchpad) disjoint from layout-tree tiles.
- Setup Tour's suggested arrangement (`src/onboarding_plan.blood`, `src/app/arrange.blood`) is a title-free one-shot
  classifier with undo; it never writes a `route` rule.

## Product Invariants

- A logical slot is product identity; a physical `AXWindow` binding is replaceable evidence. Native-tab replacement
  preserves slot, order, weight, nested layout, workspace, Fullscreen Layout, and focus intent.
- Incomplete or timed-out observations never prove absence. Ambiguous native-tab evidence holds bindings during its
  bounded settle window; only repeated complete observations retire unresolved bindings.
- One accepted observation produces one coherent model revision; native writes converge toward it.
- Rules are ordered and first-match. Named workspaces A-Z share the same workspace identity and route schema as
  numbered workspaces 1-10; do not introduce an orthogonal app-space schema.
- Automatic tiling starts when Accessibility permission and hotkeys are available; never document an unconditional
  paused startup.

## Recovery And Persistence Invariants

- Persist a window's original frame to `parked-windows.json` before moving it off-screen; remove that entry only after
  restoration is confirmed and removal is durably persisted (rolling back in memory on persistence failure).
- Pause, quit, restart-for-install, hotkey failure, and worker failure favor restoration. Never recommend deleting
  `parked-windows.json` before restoration is confirmed.
- Exit restoration is bounded (`src/app/app_loop/exit.blood`, `restart.blood`): quit and AppKit termination retry for
  15 s then exit keeping unrestored entries in `parked-windows.json` (at once if the worker is gone); `ctl restart` and
  `Install & restart` cancel after 45 s and keep running.
- `workspace-state.json` validates before restoration; invalid config or workspace state may be ignored so parked
  recovery proceeds, while malformed `parked-windows.json` arrays salvage valid entries and quarantine corrupt ones to
  mode-`0600` `parked-windows.corrupt*.json` (non-arrays halt startup untouched).
- Persist workspace and layout mutations atomically. Never change state paths or schemas without migration/recovery
  tests and synchronized docs.

## Privacy And Security Invariants

- Accessibility is used only for window observation, focus, movement, resizing, input/display context, and pressing the
  focused app's own `Move Tab to New Window` menu item on `move-tab`. Never require disabling SIP.
- Window titles and `AXDocument` paths may be stored locally in mode-`0600` `window-memory.json` solely for
  multi-window relaunch matching and must never enter logs, `spaceman doctor`, debug output, HUD/switcher/overlay UI,
  fixtures, snapshots, or control responses. My Spaceman's one exception: Settings › Rules' title filter sheet reads
  its app's open-window titles off the main thread when it opens and holds them in memory only while open
  (`agent/src/map/fork_title_picker.blood`).
- No telemetry or unreviewed network access. `src/updater.blood` is the sole network path (release builds only,
  release-service manifest and `files/` only, User-Agent only). It asks through `/usr/bin/curl` on Security.framework
  and refuses a `curl` that would check certificates any other way (`src/updater/transport.blood`); Blood's own TLS
  is unaudited, so never use it here.
- Keep `control.sock` and `control.lock` at mode `0600` under Application Support with bounded requests and
  single-agent locking.
- Treat `_AXUIElementGetWindow`, SkyLight single-window focus (`src/macos/apply/single_window.blood`), and SkyLight
  symbolic hotkeys (`src/macos/symbolic_hotkeys.blood`) as narrow private-API risks; never claim Mac App Store support.
  Only `SymbolicHotKeyGuard` disables Dock `⌘Tab`, only after its pipe-EOF
  watchdog (`--symbolic-hotkey-watchdog`) is armed, and never in tests or on a desk Mac.

## Thread And FFI Invariants

- AppKit/status UI stays on the main thread; `AXObserver` run-loop objects stay on the dedicated AX event thread.
- Window-management work and its AX handle cache stay on the worker thread, except presenter lanes
  (`src/macos/presenter.blood`) and scoped per-app apply lanes (`src/macos/apply/managed.blood`), each opening and dropping
  its own app handles locally.
- Native handles (`AXUIElement`, `AXObserver`, Core Foundation run-loop values, Objective-C objects) never enter
  logical models, persisted state, or cross-thread messages; native callbacks only invalidate/request observation.
- Keep unsafe FFI narrow, typed, dynamically checked where applicable, and behind safe Blood functions. C symbols are
  listed in the package's `ffi` block, Objective-C lives in thin shims (`src/native/`, `agent/src/native/`), and
  `std.Unsafe` is provided only inside the function that needs it.

## Verification And Live-Test Safety

- Run `scripts/check` (`--no-web` skips `website/`) before merging. While working, run `scripts/blood check` and the
  tests of what you touched (`scripts/blood test src/layout_tree_tests.blood`). After changing a `main`, also build it:
  `blood build` refuses things `blood check` accepts.
- Prefer fixture replay, unit tests, and dry-run commands. Disable AeroSpace and every other window manager before
  launching any process that applies frames (`live-*.sh` capture and restore AeroSpace themselves).
- Live harnesses (`scripts/live-ghostty-tabs.sh`, `scripts/live-workspaces.sh`, `scripts/gauntlet.sh` — see
  [docs/development.md](docs/development.md)) must isolate state via `SPACEMAN_APPLICATION_SUPPORT` and never touch
  unrelated user windows; run `scripts/gauntlet.sh` only on a disposable macOS VM or test Mac (`--host`), never on an
  active desk Mac.

## Documentation And Release Rules

- Update `README.md` and `docs/` in the same change whenever user-facing controls, menu labels, shortcuts, CLI
  commands, config keys, env vars, state paths/schemas, privacy output, compatibility, or recovery behavior change.
  Verify every command and label against source.
- A Developer ID-signed source build is not a public release artifact (never tell artifact users they need a Developer
  ID identity). Public release readiness requires notarization/stapling, checksummed archive verification
  (`scripts/validate-release.sh`), minimum-OS/arch validation, and clean-machine install/upgrade/recovery/uninstall
  qualification; see [docs/releasing.md](docs/releasing.md).
