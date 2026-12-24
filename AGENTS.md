# Spaceman Contributor Guide

This file is the engineering contract for Spaceman. `README.md` and `docs/` describe current user behavior.

## My Spaceman Fork

- This repository is My Spaceman, a personal fork; see [fork/README.md](fork/README.md). Upstream does not take PRs.
  Work is tracked in Linear project `my-spaceman` (P-MY-12); name the issue (`MY-127`) in branch, PR title, and PR body.
- Keep fork changes small and marked so `git merge upstream/dev` stays easy: identity in `src/fork.rs` and
  `scripts/build-app.sh`, never in `app/Info.plist` or Cargo versions. Mark fork-only config keys, docs, and
  comments with `My Spaceman`, and put new fork code in its own files (`src/config/float_size.rs`) where possible.
- Bump `fork/VERSION` and add a `fork/CHANGELOG.md` entry in every PR that changes behavior, plus a user-facing
  Korean entry in `fork/RELEASE_NOTES.ko.md`, which Settings shows; upstream's version changes only through upstream merges.
- Build and install: `scripts/install-app.sh` builds, signs with the self-signed `my-spaceman Dev` identity in the
  login keychain, installs `/Applications/My Spaceman.app` (bundle ID `io.devookim.MySpaceman`), links
  `~/.local/bin/spaceman`, restores every window before swapping, and deletes the bundle it built; with `--bundle`,
  delete that one yourself, or Spotlight shows two apps. There is no Developer ID certificate or full
  Xcode here. The stable identity keeps Accessibility granted across builds; never sign the installed app ad hoc
  (`SPACEMAN_CODESIGN_IDENTITY=-`), which loses the grant. Check `spaceman ctl status` for `"mode":"automatic"`.
- Use Rust 1.100.0 through rustup: prefix commands with `PATH=/opt/homebrew/opt/rustup/bin:$PATH`, since
  `~/.cargo/bin/cargo` points straight at a stable toolchain and ignores `rust-toolchain.toml`.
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
- Code shape: keep Rust files under 800 non-test lines (1,500 hard cap, 1,000 for test files; `scripts/file-size.sh`)
  and move prefix families (`x.rs` + 2+ `x_*.rs`, or 3+ `x_*.rs`) into `x/` (`scripts/folder-shape.sh`).

## Architecture

- Two crates: `spaceman` (`src/`, library, reconciler, runtime, CLI, and `control.sock` client/server) and
  `spaceman-agent` (`agent/`, single-process Rune host for Settings, Setup Tour, non-activating Workspace HUD, `⌘Tab`
  Desk Switcher, Window Overlay, and `--playground` scenes).
- Settings UI uses the token and ratchet system in `agent/src/controls/` and `agent/src/design_tokens.rs`; follow
  [docs/design-system.md](docs/design-system.md) and render scenes with `scripts/snap-set.sh` before and after UI changes.
- Main thread owns AppKit/Rune windows, the status item, `InputSupervisor` (`src/input_supervisor.rs`), and
  geometry-based pointer/gesture tracking. Never make synchronous AX calls on the main thread.
- Worker thread owns `WorkspaceRuntime` (`src/app/runtime.rs`), reading time only through `WorkspaceBackend::now` so
  fake-backend tests (`src/app/tests/`) step deterministically. Untiled windows have one `Residency`
  (`src/workspace/residency.rs`: floating or Scratchpad) disjoint from layout-tree tiles.
- Setup Tour's suggested arrangement (`src/onboarding_plan.rs`, `src/app/arrange.rs`) is a title-free one-shot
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
- Exit restoration is bounded (`src/app/app_loop/exit.rs`, `restart.rs`): quit and AppKit termination retry for 15 s
  then exit keeping unrestored entries in `parked-windows.json` (at once if the worker is gone); `ctl restart` and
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
  (`agent/src/map/fork_title_picker.rs`).
- No telemetry or unreviewed network access. `src/updater.rs` is the sole network path (release builds only,
  release-service manifest and `files/` only, User-Agent only).
- Keep `control.sock` and `control.lock` at mode `0600` under Application Support with bounded requests and
  single-agent locking.
- Treat `_AXUIElementGetWindow`, SkyLight single-window focus (`src/macos/apply/single_window.rs`), and SkyLight
  symbolic hotkeys (`src/macos/symbolic_hotkeys.rs`) as narrow private-API risks; never claim Mac App Store support. Only `SymbolicHotKeyGuard` disables Dock `⌘Tab`, only after its pipe-EOF
  watchdog (`--symbolic-hotkey-watchdog`) is armed, and never in tests or on a desk Mac.

## Thread And FFI Invariants

- AppKit/status UI stays on the main thread; `AXObserver` run-loop objects stay on the dedicated AX event thread.
- Window-management work and its thread-local AX handle cache stay on the worker thread, except presenter lanes
  (`src/macos/presenter.rs`) and scoped per-app apply lanes (`src/macos/apply/managed.rs`), each opening and dropping
  its own app handles locally.
- Native handles (`AXUIElement`, `AXObserver`, Core Foundation run-loop values, Objective-C objects) never enter
  logical models, persisted state, or cross-thread messages; native callbacks only invalidate/request observation.
- Keep unsafe FFI narrow, typed, dynamically checked where applicable, and behind safe Rust boundaries without relaxing
  crate-wide unsafe policy.

## Verification And Live-Test Safety

- Run `scripts/check` (`--no-web` skips `website/`) before merging.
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
