# Moving to Blood

My Spaceman is written in Rust. This is what to know when it moves to
[Blood](https://github.com/anomalyco/blood). It comes from a full port and a side-by-side comparison
made on 2026-12-31 (MY-153), with Blood 0.0.28. Check what has changed since before relying on it.

## Where things stand

- **Upstream** has its own Blood version on its
  [`blood`](https://github.com/anomalyco/spaceman/tree/blood) branch: a rewrite, in beta, which its
  README calls feature-complete against 0.3.11. No signed build was out yet, and fixes still went
  into the Rust `dev` as well.
- **The fork** was ported file by file on the branch `my-153-blood-port`. The branch is not pushed: it
  is only in the clone on the author's Mac. It passes its 2,583 tests, and it ran as the real window
  manager for five minutes.
- **The fork stays on Rust** until upstream releases its Blood version or stops fixing `dev`. With Blood
  the app is smaller, and it builds and starts faster. Once it runs, nothing is noticeably faster
  ([Numbers](#numbers)).

## How to move

Start from upstream's `blood` branch and put the fork's changes on top. Don't continue
`my-153-blood-port`: upstream's changes can't be merged into it. Take code from it.

1. See where upstream is and what it needs. It needed macOS 15, Apple silicon, and Xcode 26 for
   `AppIcon.icon` alone. The author's Mac has no Xcode; the fork uses a finished `fork/AppIcon.icns`.

   ```sh
   git fetch upstream
   git log --oneline -10 upstream/blood
   git show upstream/blood:README.md
   ```

2. Branch from it: `git switch -c my-NNN-blood upstream/blood`. It has no common history with `dev`, so
   neither can be merged into the other. Once it works it becomes the default branch, and `dev` stays
   as the Rust version.
3. Carry over the fork's changes, about 9,900 lines without tests, in the order below. This lists them:

   ```sh
   git diff --stat $(git merge-base dev upstream/dev)..dev -- src agent native ':!*tests*'
   ```

| Order | What | Rust files on `dev` |
| --- | --- | --- |
| 1 | Name, bundle ID, signing, icon, install, quitting while upstream runs | `src/fork.rs`, `agent/src/upstream_guard.rs`, `scripts/build-app.sh`, `scripts/install-app.sh` |
| 2 | Config keys, `spaceman config` | `src/config/{scroll,float_size,workspace_settings,language}.rs`, `src/cli/{config,document}.rs` |
| 3 | Scroll layout: strip, widths, pins, slides | `src/layout_tree/strip*`, `src/runtime/{scroll,columns,column_widths}.rs`, `src/app/{slide,scroll,strip_overhang}.rs` |
| 4 | `column` commands and their shortcuts, `balance` | `src/column_command.rs`, `src/column_width.rs`, `src/app/commands/{columns,column_width,sizing}.rs`, `src/hotkeys.rs` |
| 5 | Settings: Korean, release notes, title filter, float sizes, per workspace | `agent/src/fork_i18n*`, `agent/src/fork_release_notes*`, `agent/src/map/fork_title_picker.rs`, `agent/src/panes/layout/` |
| 6 | macOS fixes: idle CPU, Gemini focus | `src/macos/fork_window_list.rs`, `src/macos/apply/fork_pointer_loan.rs` |

Each has a Blood version on `my-153-blood-port` at the same path, ending in `.blood`, with its tests in
`*_tests.blood` beside it. Rows 2 to 4 are a good start there, though upstream splits its packages and
names differently. Row 5 is not: upstream draws its windows with AppKit in Objective-C
(`pkg/spaceman/macos/mac/`), the port with Blood's `ui`. The 8-byte lengths of MY-154 need no port.

**Do row 2 before using a real config.** Upstream's Blood version refuses the whole `config.toml` when it
meets a key it doesn't know, and it has no Scroll layout. `layout = "scroll"`, `scroll_*`, `float_*`,
`language`, `[[float_sizes]]`, `[[workspace_settings]]` and `column …` shortcuts are all the fork's.

## Trying it on a Mac in use

- Quit one version before starting the other: `spaceman ctl quit`, wait until the process is gone, then
  open the other app. A second one refuses to start.
- Copy `~/Library/Application Support/Spaceman` first. The port and the Rust version read each other's
  files. How upstream's Blood version treats the fork's `scroll_columns` in `workspace-state.json` is
  unchecked.
- Build with `scripts/build-app.sh` and open the bundle from `target/`, without installing it. The same
  bundle ID and the `my-spaceman Dev` signature keep Accessibility granted. Delete the bundle afterwards,
  or Spotlight shows two apps.
- Hidden windows stay off-screen if it dies, until either version starts again.
- Never run an agent binary to see what a flag does. A release build of the Rust agent ignores
  `--list-scenes`, `--scene` and `--snap`, which only debug builds know, and starts for real: that moved
  the user's windows once.

## Checking a port

- Feed the same random operations to both engines and compare every result, write and saved file. 510 runs
  with 1.47 million steps found no difference but the order of Rust's hash maps. Upstream has the same
  idea in `spaceman-dev parity-replay` and `parity-cli`.
- Compare the test names of both versions. 124 Rust tests had no namesake. Most were covered under another
  name; writing the missing ones turned up four defects.
- Have someone read what neither covers: the main loop, start and quit, the state files, and every call into
  macOS. That found a linked `config.toml` that never reloaded, and a slow `ctl` client that could hold up
  quitting.
- Never tried live with the port: switching workspaces, dragging, swipes, `⌘Tab`, displays coming and
  going, logging out. MY-153 has the checklist.

## Numbers

Release builds on an M4, macOS 27. The agents ran in turn, three times each, with every window move, focus
change and hotkey blocked, so what moving windows costs is not in here.

| | Rust 0.15.2 | Blood port |
| --- | --- | --- |
| Memory footprint, HUD and Labs off | 42 MB | 29 MB |
| Memory footprint right after a start with a real config | 107 MB | 100 MB |
| Highest footprint, HUD and Labs off | 43 MB | 83 MB, for a second at start |
| CPU while idle, tiling on | 1.5 % | 1.4 % |
| CPU used by starting | 0.86 s | 0.12 s |
| Workspace switch through `ctl` | 42 ms | 38 ms |
| One layout cycle, 8 windows | 17.5 µs | 23.0 µs |
| One layout cycle, 64 windows | 249 µs | 215 µs |
| Agent binary | 66.3 MB | 10.7 MB |
| Release build from nothing | 168 s | 40 s |
| Release build after one edit | 30 s | 6 s |

## What Blood does differently

These cost the port the most time. Upstream keeps its own list in `docs/blood-gaps.md` on its branch.

- `let x = items[i]`, and what a pattern binds, is a copy. `x.field = …` changes the copy without a warning.
  Edit the place itself or write the copy back.
- Integer overflow and a bad index end the process at once, on any thread: no unwinding and no cleanup, so
  windows stay parked. Bound what macOS reports before adding it up.
- `blood check` accepts programs that `blood build` refuses, about threads and about ownership. Build both
  programs before merging.
- No thread starts from under a layer that holds state, and a thread or a C callback that provides its own
  layers starts with empty ones. What everyone must see lives in C or travels as an argument.
- `SIGPIPE` ends the process unless `main` calls `std.sys.Process.ignore_sigpipe()`.
- `std.sys.Fs.stat` describes a link, not the file behind it; `stat_follow_os` follows it.
- An ordered `std.sys.Fs.sync` is `F_BARRIERFSYNC`, about four times as slow as `fsync`, and the recovery file
  is written that way before windows are parked.
- Whoever asks AppKit for the application first decides its class. Create an `NSApplication` subclass before
  anything reads the screens.
- Blood's `ui` mixes colors in linear light, so a translucent white is much brighter than in CSS.
- Its runtime needs macOS 14.4.
