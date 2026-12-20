#!/bin/sh
# Builds target/Spaceman.app and signs it with SPACEMAN_CODESIGN_IDENTITY, else the
# keychain's first Developer ID identity, else My Spaceman's self-signed "my-spaceman Dev"
# (a stable identity, so Accessibility stays granted across builds).
# SPACEMAN_CODESIGN_IDENTITY=- signs ad hoc, and any other non-Developer ID
# identity (such as a self-signed certificate) signs locally: both skip the
# secure timestamp, and neither build can be distributed or notarized.
# SPACEMAN_RELEASE_UNSIGNED=1 skips signing: the Release workflow's build job
# makes the bundle that way and its sign job signs it (.github/release/).
# With it, SPACEMAN_RELEASE_CHANNEL (stable or dev) and SPACEMAN_RELEASE_VERSION
# stamp the channel and version the workflow publishes this build as
# (src/updater/stamp.rs); set both or neither.
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
bundle="$root/target/Spaceman.app"
identity=${SPACEMAN_CODESIGN_IDENTITY:-}
bundle_id=io.devookim.MySpaceman  # src/fork.rs BUNDLE_ID
unsigned=${SPACEMAN_RELEASE_UNSIGNED:-}
deployment_target=$(/usr/bin/plutil -extract LSMinimumSystemVersion raw "$root/app/Info.plist")
sdk_version=$(/usr/bin/xcrun --sdk macosx --show-sdk-version)
cargo_bin=${CARGO:-}

if [ -z "$cargo_bin" ]; then
  cargo_bin=$(command -v cargo 2>/dev/null || true)
fi
if [ -z "$cargo_bin" ] && [ -x "$HOME/.cargo/bin/cargo" ]; then
  cargo_bin="$HOME/.cargo/bin/cargo"
fi
if [ -z "$cargo_bin" ] || ! command -v "$cargo_bin" >/dev/null 2>&1; then
  echo "cargo was not found; install Rust 1.100.0 or set CARGO to its absolute path." >&2
  exit 1
fi

case "$unsigned" in
  ''|1) ;;
  *)
    echo "SPACEMAN_RELEASE_UNSIGNED must be 1 or unset, not '$unsigned'." >&2
    exit 1
    ;;
esac
if [ -z "$unsigned" ]; then
  if [ -z "$identity" ]; then
    identity=$(security find-identity -v -p codesigning \
      | sed -n 's/.*"\(Developer ID Application:[^"]*\)".*/\1/p' \
      | head -1)
  fi
  if [ -z "$identity" ] && security find-identity -v -p codesigning | grep -q '"my-spaceman Dev"'; then
    identity="my-spaceman Dev"
  fi
  if [ -z "$identity" ]; then
    echo "No Developer ID Application or \"my-spaceman Dev\" identity found; set" \
      "SPACEMAN_CODESIGN_IDENTITY (- signs ad hoc for this Mac only)." >&2
    exit 1
  fi
fi
# Developer ID signatures carry Apple's secure timestamp; ad hoc and local identities cannot.
timestamp_flag=--timestamp
case "$identity" in
  "Developer ID Application:"*) ;;
  *) timestamp_flag=--timestamp=none ;;
esac

release_channel=${SPACEMAN_RELEASE_CHANNEL:-}
release_version=${SPACEMAN_RELEASE_VERSION:-}
case "$release_channel" in
  ''|stable|dev) ;;
  *)
    echo "SPACEMAN_RELEASE_CHANNEL must be stable, dev or unset, not '$release_channel'." >&2
    exit 1
    ;;
esac
case "$release_version" in
  '') ;;
  .*|*[!A-Za-z0-9.+_-]*)
    echo "SPACEMAN_RELEASE_VERSION must be a version name, not '$release_version'." >&2
    exit 1
    ;;
esac
if { [ -n "$release_channel" ] && [ -z "$release_version" ]; } ||
  { [ -z "$release_channel" ] && [ -n "$release_version" ]; }; then
  echo "Set both SPACEMAN_RELEASE_CHANNEL and SPACEMAN_RELEASE_VERSION, or neither." >&2
  exit 1
fi

# Only the Release workflow builds unsigned, and only its builds update themselves from
# anoma.ly/release (src/updater.rs); every other build is a source build that never checks.
if [ -n "$unsigned" ] && [ -n "$release_channel" ]; then
  export SPACEMAN_RELEASE_BUILD=1
  export SPACEMAN_RELEASE_CHANNEL="$release_channel" SPACEMAN_RELEASE_VERSION="$release_version"
else
  unset SPACEMAN_RELEASE_BUILD SPACEMAN_RELEASE_CHANNEL SPACEMAN_RELEASE_VERSION
fi
CARGO_TARGET_DIR="$root/target" \
  "$cargo_bin" build --manifest-path "$root/Cargo.toml" --release --locked --workspace --bins
# A global MACOSX_DEPLOYMENT_TARGET also applies to host-side proc-macro
# dylibs, which must remain loadable by the build host. Set the deployment
# command only on the final app executables before they are signed.
for executable in spaceman-agent spaceman; do
  path="$root/target/release/$executable"
  patched="$path.deployment-target"
  /usr/bin/vtool -set-build-version macos "$deployment_target" "$sdk_version" \
    -replace -output "$patched" "$path"
  /bin/chmod 755 "$patched"
  /bin/mv "$patched" "$path"
done
rm -rf "$bundle"
mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
cp "$root/target/release/spaceman-agent" "$bundle/Contents/MacOS/spaceman-agent"
cp "$root/target/release/spaceman" "$bundle/Contents/MacOS/spaceman"
cp "$root/app/Info.plist" "$bundle/Contents/Info.plist"
# My Spaceman identity (src/fork.rs): its own name, bundle ID, version and icon on top of
# upstream's app/Info.plist, which stays untouched (with upstream's version) so upstream merges
# cleanly. The icon is fork/AppIcon.icns (fork/icon.swift), so actool and full Xcode are not needed.
plist="$bundle/Contents/Info.plist"
upstream_version=$(/usr/bin/plutil -extract CFBundleShortVersionString raw "$plist")
fork_version=$(tr -d '[:space:]' < "$root/fork/VERSION")
/usr/bin/plutil -replace CFBundleIdentifier -string "$bundle_id" "$plist"
/usr/bin/plutil -replace CFBundleName -string "My Spaceman" "$plist"
/usr/bin/plutil -replace CFBundleDisplayName -string "My Spaceman" "$plist"
/usr/bin/plutil -replace CFBundleShortVersionString -string "$fork_version" "$plist"
/usr/bin/plutil -replace MySpacemanUpstreamVersion -string "$upstream_version" "$plist"
/usr/bin/plutil -replace CFBundleURLTypes.0.CFBundleURLName -string "$bundle_id.url" "$plist"
/usr/bin/plutil -replace NSAccessibilityUsageDescription \
  -string "My Spaceman uses Accessibility access to observe and tile application windows." "$plist"
/usr/bin/plutil -remove CFBundleIconName "$plist"
cp "$root/fork/AppIcon.icns" "$bundle/Contents/Resources/AppIcon.icns"
plutil -lint "$bundle/Contents/Info.plist" >/dev/null
if [ -n "$unsigned" ]; then
  printf '%s\n' "$bundle"
  exit 0
fi
# Inside out: nested executables before the bundle that contains them, so
# `codesign --verify --deep --strict` sees every architecture signed.
codesign --force "$timestamp_flag" --options runtime --sign "$identity" \
  "$bundle/Contents/MacOS/spaceman"
codesign --force "$timestamp_flag" --options runtime --sign "$identity" \
  "$bundle/Contents/MacOS/spaceman-agent"
codesign --force "$timestamp_flag" --options runtime --sign "$identity" \
  --identifier "$bundle_id" \
  "$bundle"
codesign --verify --deep --strict "$bundle"

printf '%s\n' "$bundle"
