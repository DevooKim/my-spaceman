# Development

Read [AGENTS.md](../AGENTS.md) before changing implementation; it defines Spaceman's architecture
and safety invariants.

## Toolchain

Spaceman is written in [Blood](https://github.com/anomalyco/blood). `workspace.blood` pins the
compiler, and `scripts/install-blood` installs that version into `~/.blood` after checking its
SHA-256. `scripts/blood` runs it from `PATH` or `~/.blood/bin`; it fails instead of asking when the
pinned version is missing. `blood guide` documents the language and its tools.

The workspace has two packages, `src/` and `agent/src/`. The root `package.blood` only names
`spaceman.main` as the program, since `blood build` refuses a `main` in a package that another one
depends on otherwise; `blood check` does not catch that. `package.lock` pins the dependencies: after
changing `deps`, run `scripts/blood pkg lock`, and after changing the compiler version,
`scripts/blood pkg update`.

Two generated files are committed, and `scripts/check` fails when they are stale:

| File | Written by | From |
| --- | --- | --- |
| `src/version.blood` | `scripts/stamp-version` | `fork/VERSION`, `app/Info.plist` |
| `agent/src/fork_release_notes/text.blood` | `scripts/stamp-release-notes` | `fork/CHANGELOG.md`, `fork/RELEASE_NOTES.ko.md` |

## Dev Loop

```sh
scripts/dev          # build and install now, then again on every save
scripts/dev --once   # build and install once
```

Each install restores parked windows (up to 60 s, aborting the swap on timeout), replaces
`/Applications/Spaceman.app`, and resumes tiling. `scripts/install-app.sh --bundle PATH --wait-idle
SECS` waits for keyboard and mouse idle first; LaunchAgent `anomaly.spaceman.updater`
(`scripts/spaceman-updater`, installed via `scripts/install-updater`) uses it to follow `dev`.

## Verify

```sh
scripts/check            # file size, folder shape, design tokens, metadata, installer, check, lint, tests, CA roots, binaries, config, website
scripts/check --no-web   # same checks without website/
```

`blood lint` warnings fail the check; its advice does not and is not shown (`scripts/blood lint` prints
it). `blood-lint.json` turns off `silent_catch`. Blood has no formatter or advisory database yet.

Focused non-window unit suites and read-only / dry-run probes:

```sh
scripts/blood test src/app/tests
scripts/blood test src/app/input_tests.blood
scripts/blood test src/layout_tree_tests.blood
scripts/blood test src/geometry_tests.blood
scripts/blood test -k 'column pin'

scripts/blood run spaceman.main -- config-check config.example.toml
scripts/blood run spaceman.main -- displays
scripts/blood run spaceman.main -- snapshot
scripts/blood run spaceman.main -- retile
scripts/blood run spaceman.main -- watch 20
```

Render headless Settings scenes before and after UI changes
([Design system › Verification](design-system.md#verification)):

```sh
scripts/blood run spaceman.agent.main -- --list-scenes
OUT=captures/after SIZES="860x580 920x660" THEMES="dark light" scripts/snap-set.sh general hud-customize
```

Commands passed `--apply` and `Spaceman.app` move real windows: disable other window managers and
use disposable windows first (the `live-*.sh` scripts below instead require AeroSpace initially so
they can capture and restore its baseline).

## Live Acceptance

```sh
./scripts/build-app.sh
./scripts/live-ghostty-tabs.sh
./scripts/live-workspaces.sh
```

`live-workspaces.sh` runs `target/Spaceman.app` isolated via `SPACEMAN_APPLICATION_SUPPORT`;
`live-ghostty-tabs.sh` runs a non-persistent `watch-window` probe. Read each script and confirm
display and Ghostty preconditions before running.

## Live Gauntlet

```sh
./scripts/build-app.sh
./scripts/gauntlet.sh                                 # local disposable Mac/VM
./scripts/gauntlet.sh --host user@test-mac            # remote Mac over SSH (GAUNTLET_SSH overrides ssh)
./scripts/gauntlet.sh --only switch,reflow --reflow-budget-ms 300
```

`gauntlet.sh` compiles `scripts/gauntlet/*.swift` into `target/gauntlet/SpacemanGauntlet.app` and
drives `Spaceman.app` against three disposable windows (ignoring other running apps via isolated
`SPACEMAN_APPLICATION_SUPPORT`, `SPACEMAN_CONFIG`, and `SPACEMAN_DISABLE_UPDATES=1`), checking every
step against both `CGWindowListCopyWindowInfo` and Spaceman's own `ctl debug`, `ctl status`,
`parked-windows.json`, `agent.log`, and `doctor`. It covers boot/tiling, switches/parking, focus,
minimize/hide reflow budgets, float, Scratchpad, `kill -9` recovery, and clean quit restoration,
writing `receipt.json`, `snapshots/`, `doctor.txt`, and `state/` under `--out`
(default `/tmp/spaceman-gauntlet-<timestamp>`). Run it on a disposable macOS VM or dedicated test
Mac with Accessibility granted to the Developer ID signature, never on an active desk Mac.

## Documentation Checks

Update `README.md` and `docs/` in the same change whenever controls, menu labels, config keys, CLI
commands, paths, privacy output, or recovery semantics change:

```sh
rg -n '\[[^]]+\]\([^)]+' --glob '*.md'
git diff --check
```