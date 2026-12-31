# My Spaceman

A personal fork of [anomalyco/spaceman](https://github.com/anomalyco/spaceman) (MIT), rewritten in
[Blood](https://github.com/anomalyco/blood). Upstream is written in Rust, so `git merge upstream/dev`
no longer applies to code: upstream fixes are ported by hand (see
[Updating from upstream](#updating-from-upstream)). Everything fork-specific lives here or is marked
`My Spaceman` / `src/fork.blood` in code, which still tells a port what upstream has and what it does
not.

## Identity

| | My Spaceman | Upstream |
| --- | --- | --- |
| App | `/Applications/My Spaceman.app` | `Spaceman.app` |
| Bundle ID | `io.devookim.MySpaceman` | `anomaly.spaceman` |
| Version | `fork/VERSION` | `app/Info.plist` |
| Needs | macOS 14.4 (Blood's runtime) | macOS 14.0 |
| Icon | `fork/AppIcon.icns` (orange, `MY` badge) | `app/AppIcon.icon` |

`scripts/build-app.sh` stamps the name, bundle ID, fork version (`CFBundleShortVersionString`),
upstream version (`MySpacemanUpstreamVersion`) and icon onto `app/Info.plist`, which keeps upstream's
values except for `LSMinimumSystemVersion`.
State and config paths (`~/Library/Application Support/Spaceman`, `~/.config/spaceman`) are shared
with upstream, so the two never run together: My Spaceman shows an alert and quits at launch while
upstream Spaceman runs, and the shared `control.lock` stops whichever starts second.

## Signing

Builds sign with the self-signed `my-spaceman Dev` code-signing identity (login keychain, trusted for
code signing) when no Developer ID identity exists. A stable identity keeps Accessibility granted
across builds; an ad hoc signature (`SPACEMAN_CODESIGN_IDENTITY=-`) changes with every build.

## Versions

- **Fork version** (`fork/VERSION`, semver): bump it in each PR that changes behavior, and add an
  entry to `fork/CHANGELOG.md` and a user-facing Korean entry to `fork/RELEASE_NOTES.ko.md`. Then run
  `scripts/stamp-version` and `scripts/stamp-release-notes`, which write them into the source the
  build embeds, and commit the result.
  Patch for fixes, minor for features, major for breaking config. Settings › `Release notes` (the
  link in the sidebar's foot) shows the Korean file in Korean Settings, written from 0.12.0 on, and
  `fork/CHANGELOG.md` otherwise; both are embedded in the build.
- **Upstream version** (`app/Info.plist`): the upstream release whose changes are all ported. Change it
  only when a port reaches the next release, run `scripts/stamp-version`, and record it in
  `fork/CHANGELOG.md`.

## Updating from upstream

There is no common code to merge. Everything up to upstream's commit `c6cc0ed` (33 commits after
`v0.3.11`) is ported. Read what changed since and carry it over:

```sh
git fetch upstream
git log --oneline c6cc0ed..upstream/dev -- src agent native
git diff c6cc0ed..upstream/dev -- src/layout_tree.rs   # goes into src/layout_tree.blood
scripts/check --no-web
```

A Blood file sits where the Rust one did (`src/x/y.rs` is `src/x/y.blood`; its tests are in
`*_tests.blood` beside it). Port upstream's tests with each fix. Docs, `website/`, `changelog/` and
`fixtures/` are not code and can still be taken with `git checkout upstream/dev -- <path>` where the
fork has not changed them.

Then write the new last commit above, bump the fork's patch version and note the port in
`fork/CHANGELOG.md`. If
upstream changes `app/AppIcon.icon`, rebuild `fork/upstream-AppIcon.icns` from a release bundle and
regenerate the fork icon: `swift fork/icon.swift fork/upstream-AppIcon.icns fork/AppIcon.icns`.
