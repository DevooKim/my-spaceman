# My Spaceman

A personal fork of [anomalyco/spaceman](https://github.com/anomalyco/spaceman) (MIT). Everything
fork-specific lives here or is marked `My Spaceman` / `src/fork.rs` in code, so upstream merges stay
small.

## Identity

| | My Spaceman | Upstream |
| --- | --- | --- |
| App | `/Applications/My Spaceman.app` | `Spaceman.app` |
| Bundle ID | `io.devookim.MySpaceman` | `anomaly.spaceman` |
| Version | `fork/VERSION` | `Cargo.toml`, `app/Info.plist` |
| Icon | `fork/AppIcon.icns` (orange, `MY` badge) | `app/AppIcon.icon` |

`scripts/build-app.sh` stamps the name, bundle ID, fork version (`CFBundleShortVersionString`),
upstream version (`MySpacemanUpstreamVersion`) and icon onto upstream's untouched `app/Info.plist`.
State and config paths (`~/Library/Application Support/Spaceman`, `~/.config/spaceman`) are shared
with upstream, so the two never run together: My Spaceman shows an alert and quits at launch while
upstream Spaceman runs, and the shared `control.lock` stops whichever starts second.

## Signing

Builds sign with the self-signed `my-spaceman Dev` code-signing identity (login keychain, trusted for
code signing) when no Developer ID identity exists. A stable identity keeps Accessibility granted
across builds; an ad hoc signature (`SPACEMAN_CODESIGN_IDENTITY=-`) changes with every build.

## Versions

- **Fork version** (`fork/VERSION`, semver): bump it in each PR that changes behavior, and add an
  entry to `fork/CHANGELOG.md` and a user-facing Korean entry to `fork/RELEASE_NOTES.ko.md`.
  Patch for fixes, minor for features, major for breaking config. Settings › `Release notes` (the
  link in the sidebar's foot) shows the Korean file in Korean Settings, written from 0.12.0 on, and
  `fork/CHANGELOG.md` otherwise; both are embedded in the build.
- **Upstream version** (`Cargo.toml`, `agent/Cargo.toml`, `app/Info.plist`): only changes by merging
  upstream. Never edit it by hand. Record each upstream merge in `fork/CHANGELOG.md`.

## Updating from upstream

```sh
git fetch upstream
git merge upstream/dev        # resolve conflicts, keeping fork changes
scripts/check --no-web
```

Then bump the fork's patch version and note the new upstream version in `fork/CHANGELOG.md`. If
upstream changes `app/AppIcon.icon`, rebuild `fork/upstream-AppIcon.icns` from a release bundle and
regenerate the fork icon: `swift fork/icon.swift fork/upstream-AppIcon.icns fork/AppIcon.icns`.

Upstream also has a version written in Blood. [BLOOD.md](BLOOD.md) says when and how the fork should follow.
