#!/usr/bin/env bash
#
# Build, sign and package the Mac App Store build.
#
# This script never changes App Store Connect and never touches a submitted
# build. It produces a signed `.pkg` that a person can upload after reviewing
# the result.
#
# Required environment:
#   APPLE_TEAM_ID                 Apple Developer team id (for example L3QHLDRPAY)
#   APPLE_SIGNING_IDENTITY        "Apple Distribution: ... (TEAMID)"
#   APPLE_INSTALLER_IDENTITY      "3rd Party Mac Developer Installer: ... (TEAMID)"
#   APPLE_PROVISIONING_PROFILE    MAC_APP_STORE profile for this bundle id
#   MAS_VERSION                   App Store marketing version (for example 1.0.0)
#   BUILD_VERSION                 App Store build number (for example 3)
#
# Optional:
#   TARGET=universal-apple-darwin  build target; the default is universal
#   OUT_DIR=release/mas            where the `.pkg` is written
#
# Usage:
#   scripts/mas-build.sh [--skip-gate] [--allow-dirty] [--out <dir>]
#
# MAS_VERSION is the App Store line's marketing version, not necessarily the
# package.json version used by the direct GitHub release. The build script
# injects it into both the bundle and the front end so Settings and App Store
# Connect agree.
#
set -euo pipefail

REPO_ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)"
cd "$REPO_ROOT"

# The gate is a direct-build check; do not let a caller's channel/version
# overrides change what it tests. The build below sets both explicitly.
unset VITE_APP_CHANNEL VITE_APP_VERSION

SKIP_GATE=0
ALLOW_DIRTY=0
OUT_DIR="release/mas"
TARGET="${TARGET:-universal-apple-darwin}"

while (( $# > 0 )); do
  case "$1" in
    --skip-gate)   SKIP_GATE=1 ;;
    --allow-dirty) ALLOW_DIRTY=1 ;;
    --out)         OUT_DIR="${2:?--out needs a directory}"; shift ;;
    -h|--help)     sed -n '2,28p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "Unknown argument: $1" >&2; exit 64 ;;
  esac
  shift
done

die() { echo "mas-build: $*" >&2; exit 1; }
step() { echo; echo "==> $*"; }

for command_name in cargo codesign git lipo node pnpm plutil rustup security shasum xcrun; do
  command -v "$command_name" >/dev/null 2>&1 || die "required command is unavailable: $command_name"
done
[[ -x /usr/libexec/PlistBuddy ]] || die "required command is unavailable: /usr/libexec/PlistBuddy"

: "${APPLE_TEAM_ID:?Set APPLE_TEAM_ID}"
: "${APPLE_SIGNING_IDENTITY:?Set APPLE_SIGNING_IDENTITY}"
: "${APPLE_INSTALLER_IDENTITY:?Set APPLE_INSTALLER_IDENTITY}"
: "${APPLE_PROVISIONING_PROFILE:?Set APPLE_PROVISIONING_PROFILE}"
: "${MAS_VERSION:?Set MAS_VERSION to the App Store marketing version}"
: "${BUILD_VERSION:?Set BUILD_VERSION to the App Store build number}"

[[ "$MAS_VERSION" =~ ^[0-9]+(\.[0-9]+){2}$ ]] \
  || die "MAS_VERSION must have three numeric components, for example 1.0.0"
[[ "$BUILD_VERSION" =~ ^[1-9][0-9]*$ ]] \
  || die "BUILD_VERSION must be a positive integer"

[[ -f "$APPLE_PROVISIONING_PROFILE" ]] \
  || die "provisioning profile does not exist: $APPLE_PROVISIONING_PROFILE"
[[ "$APPLE_PROVISIONING_PROFILE" == *.provisionprofile || "$APPLE_PROVISIONING_PROFILE" == *.mobileprovision ]] \
  || die "provisioning profile must end in .provisionprofile or .mobileprovision"

# --------------------------------------------------------------- preconditions

step "Preconditions"

if (( ALLOW_DIRTY == 0 )); then
  [[ -z "$(git status --porcelain)" ]] \
    || die "the working tree has local changes; commit them or pass --allow-dirty for a trial"
fi

PACKAGE_VERSION="$(node -p "require('./package.json').version")"
if [[ "$PACKAGE_VERSION" != "$MAS_VERSION" ]]; then
  echo "note: package.json is $PACKAGE_VERSION; this App Store build uses MAS_VERSION=$MAS_VERSION"
fi

for target in aarch64-apple-darwin x86_64-apple-darwin; do
  if [[ "$TARGET" == "universal-apple-darwin" ]]; then
    rustup target list --installed | grep -qx "$target" \
      || die "rust target $target is missing; run: rustup target add $target"
  fi
done
if [[ "$TARGET" != "universal-apple-darwin" ]]; then
  rustup target list --installed | grep -qx "$TARGET" \
    || die "rust target $TARGET is missing"
fi

# --------------------------------------------------------------- credentials

BUILD_DIR="$REPO_ROOT/target/mas"
mkdir -p "$BUILD_DIR"

PROFILE="$BUILD_DIR/embedded.provisionprofile"
cp "$APPLE_PROVISIONING_PROFILE" "$PROFILE"
chmod 644 "$PROFILE"

PROFILE_PLIST="$BUILD_DIR/profile.plist"
security cms -D -i "$PROFILE" > "$PROFILE_PLIST"
PROFILE_TEAM="$(plutil -extract TeamIdentifier.0 raw "$PROFILE_PLIST")"
PROFILE_BUNDLE="$(node -p "require('./src-tauri/tauri.conf.json').identifier")"
PROFILE_APP_ID="$(/usr/libexec/PlistBuddy -c 'Print :Entitlements:com.apple.application-identifier' "$PROFILE_PLIST" 2>/dev/null || true)"
[[ "$PROFILE_TEAM" == "$APPLE_TEAM_ID" ]] \
  || die "profile team $PROFILE_TEAM does not match APPLE_TEAM_ID=$APPLE_TEAM_ID"
[[ "$PROFILE_APP_ID" == "$APPLE_TEAM_ID.$PROFILE_BUNDLE" ]] \
  || die "profile application identifier $PROFILE_APP_ID does not match $APPLE_TEAM_ID.$PROFILE_BUNDLE"

ENTITLEMENTS="$BUILD_DIR/Entitlements.plist"
cat > "$ENTITLEMENTS" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>com.apple.application-identifier</key>
    <string>${APPLE_TEAM_ID}.${PROFILE_BUNDLE}</string>
    <key>com.apple.developer.team-identifier</key>
    <string>${APPLE_TEAM_ID}</string>
    <key>com.apple.security.app-sandbox</key>
    <true/>
    <key>com.apple.security.network.client</key>
    <true/>
    <key>com.apple.security.files.user-selected.read-write</key>
    <true/>
</dict>
</plist>
EOF

CONFIG="$BUILD_DIR/tauri.mas.generated.conf.json"
node - "$MAS_VERSION" "$BUILD_VERSION" "$APPLE_SIGNING_IDENTITY" "$ENTITLEMENTS" "$PROFILE" > "$CONFIG" <<'NODE'
const [, , version, buildVersion, identity, entitlements, profile] = process.argv;
const config = {
  version,
  bundle: {
    targets: ["app"],
    createUpdaterArtifacts: false,
    macOS: {
      entitlements,
      files: {
        "embedded.provisionprofile": profile
      },
      signingIdentity: identity,
      hardenedRuntime: true,
      bundleVersion: buildVersion
    }
  }
};
process.stdout.write(JSON.stringify(config, null, 2) + "\n");
NODE

# ----------------------------------------------------------------------- gate

if (( SKIP_GATE == 0 )); then
  step "Gate"
  pnpm test
  pnpm lint:rust
else
  step "Gate skipped"
fi

# ---------------------------------------------------------------------- build

step "Building the MAS app"
VITE_APP_VERSION="$MAS_VERSION" \
  node scripts/build-channel.mjs mas \
    --target "$TARGET" \
    --config "$CONFIG" \
    --bundles app

APP="$REPO_ROOT/target/$TARGET/release/bundle/macos/Worktree Cleaner.app"
[[ -d "$APP" ]] || die "the app bundle was not produced at $APP"

# --------------------------------------------------------------- app checks

step "Embedding and validating the signed app"

PROFILE_TARGET="$APP/Contents/embedded.provisionprofile"
cp "$PROFILE" "$PROFILE_TARGET"
chmod 644 "$PROFILE_TARGET"
# Adding the profile changes the bundle seal. Re-sign the app with the same
# identity and entitlements after the profile is in the App Store location.
codesign --force --sign "$APPLE_SIGNING_IDENTITY" \
  --entitlements "$ENTITLEMENTS" --options runtime "$APP"
EMBEDDED_PROFILE="$PROFILE_TARGET"
[[ -f "$EMBEDDED_PROFILE" ]] || die "the provisioning profile is not embedded in $APP"
[[ "$(stat -f '%Lp' "$EMBEDDED_PROFILE")" == "644" ]] \
  || die "embedded.provisionprofile must have mode 644"

codesign --verify --deep --strict --verbose=2 "$APP"
# Capture once instead of piping into `grep -q`: with `pipefail`, grep closing
# the pipe early can turn a successful codesign into SIGPIPE and fail the gate.
SIGNING_AUTHORITIES="$(codesign -dv --verbose=4 "$APP" 2>&1)"
grep -Eq 'Authority=(Apple Distribution|3rd Party Mac Developer Application)' <<< "$SIGNING_AUTHORITIES" \
  || die "the app is not signed with an Apple Distribution identity"

CLI="$APP/Contents/MacOS/wtc"
[[ -x "$CLI" ]] || die "the bundled CLI was not produced at $CLI"
lipo -archs "$CLI" | grep -q 'x86_64' \
  || die "the bundled CLI is not universal"
lipo -archs "$CLI" | grep -q 'arm64' \
  || die "the bundled CLI is not universal"
codesign --verify --strict --verbose=2 "$CLI"

ENTITLEMENTS_OUT="$BUILD_DIR/app.entitlements"
codesign -d --entitlements :- "$APP" > "$ENTITLEMENTS_OUT" 2>/dev/null
grep -q 'com.apple.security.app-sandbox' "$ENTITLEMENTS_OUT" \
  || die "the app does not expose the App Sandbox entitlement"
grep -q 'com.apple.security.files.user-selected.read-write' "$ENTITLEMENTS_OUT" \
  || die "the app does not expose user-selected file access"

INFO="$APP/Contents/Info.plist"
[[ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$INFO")" == "$PROFILE_BUNDLE" ]] \
  || die "unexpected CFBundleIdentifier in $INFO"
[[ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$INFO")" == "$MAS_VERSION" ]] \
  || die "CFBundleShortVersionString does not match MAS_VERSION=$MAS_VERSION"
[[ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleVersion' "$INFO")" == "$BUILD_VERSION" ]] \
  || die "CFBundleVersion does not match BUILD_VERSION=$BUILD_VERSION"

NON_WORLD_READABLE="$(find "$APP" -type f ! -perm -004 -print -quit)"
[[ -z "$NON_WORLD_READABLE" ]] \
  || die "the app contains a file without world-read permission: $NON_WORLD_READABLE"

# ---------------------------------------------------------------------- pkg

step "Building the signed package"

mkdir -p "$REPO_ROOT/$OUT_DIR"
PKG="$REPO_ROOT/$OUT_DIR/Worktree-Cleaner-${MAS_VERSION}-${BUILD_VERSION}.pkg"
xcrun productbuild --sign "$APPLE_INSTALLER_IDENTITY" --component "$APP" /Applications "$PKG"
pkgutil --check-signature "$PKG"
shasum -a 256 "$PKG" > "$PKG.sha256"

step "Done"
echo "App:     $APP"
echo "Package: $PKG"
echo "SHA256:  $PKG.sha256"
echo
echo "This script did not upload or change App Store Connect."
echo "After reviewing the package, upload it with:"
echo "  asc builds upload --app <app-id> --pkg \"$PKG\" --version \"$MAS_VERSION\" --build-number \"$BUILD_VERSION\" --wait"
