# Mac App Store release

This is the App Store half of `docs/RELEASE.md`. It covers the build contract,
the signing and upload checks, and the submission flow. The build entry point is
`scripts/mas-build.sh`; the certificates, profile and App Store Connect
credentials still live outside the repository.

The App Store owns installation and updates for this channel. The bundle must
carry `VITE_APP_CHANNEL=mas`; then Settings hides the update check, the host
refuses the CLI installer, and the app makes no request to the GitHub release
feed. A build without that channel keeps the direct update path and must not be
submitted as the App Store build.

## 1. Credentials

The build needs:

- an **Apple Distribution** certificate and the matching private key;
- a Mac App Store provisioning profile for `com.getsayall.worktree-cleaner`;
- an App Store Connect API key for upload, or the team's equivalent upload
  credentials.

Keep them in the team credential store and the protected `mas-release`
environment. Never commit a certificate, `.p8`, provisioning profile, or upload
token. The Developer ID identity and the Tauri updater key are for the direct
DMG, not for this build.

## 2. Build

The repository entry point is `scripts/mas-build.sh`. It:

- generates the App Store entitlements (App Sandbox, outbound networking and
  user-selected file read/write);
- copies and embeds the `MAC_APP_STORE` profile with mode `644`;
- builds a universal Tauri app with the `mas` channel;
- signs the app with the Apple Distribution identity;
- verifies the bundled `wtc` sidecar exists, is universal and passes strict
  signature verification;
- creates and signs the `.pkg` with the Mac Installer Distribution identity;
- verifies the bundle id, version, build number, entitlements, profile and
  package signature.

Required environment:

| Variable | Value |
|---|---|
| `APPLE_TEAM_ID` | the Apple Developer team id |
| `APPLE_SIGNING_IDENTITY` | `Apple Distribution: … (TEAMID)` |
| `APPLE_INSTALLER_IDENTITY` | `3rd Party Mac Developer Installer: … (TEAMID)` |
| `APPLE_PROVISIONING_PROFILE` | the active `MAC_APP_STORE` profile for this bundle id |
| `MAS_VERSION` | App Store marketing version, for example `1.0.0` or `1.0.1` |
| `BUILD_VERSION` | App Store build number, for example `3` |

`MAS_VERSION` is the App Store line, not necessarily the `package.json`
version used by the direct GitHub release. The script injects it into both the
bundle and the front end so Settings and App Store Connect agree. Do not submit
`0.5.1` as a new App Store version when App Store Connect already has `1.0.0`.

```bash
APPLE_TEAM_ID="…" \
APPLE_SIGNING_IDENTITY="Apple Distribution: …" \
APPLE_INSTALLER_IDENTITY="3rd Party Mac Developer Installer: …" \
APPLE_PROVISIONING_PROFILE="/path/to/Worktree-Cleaner.provisionprofile" \
MAS_VERSION="1.0.0" \
BUILD_VERSION="3" \
scripts/mas-build.sh
```

The script never uploads, cancels a review or changes App Store Connect. The
signed package is written under `release/mas/`; the app itself is under
`target/<target>/release/bundle/macos/`.

## 3. Verify before upload

- [ ] The bundle identifier is `com.getsayall.worktree-cleaner`.
- [ ] `codesign --verify --deep --strict` accepts the `.app`.
- [ ] `Contents/MacOS/wtc` exists, is executable, reports both `x86_64` and
      `arm64` from `lipo -archs`, and passes `codesign --verify --strict`.
- [ ] `codesign -d --entitlements :-` shows the App Sandbox, outbound
      networking and user-selected file access used by `scripts/mas-build.sh`.
- [ ] `pkgutil --check-signature` accepts the `.pkg`.
- [ ] The app opens on a clean Mac and Settings says **Updates are delivered by
      the App Store**.
- [ ] Settings has no **Check for updates** button.
- [ ] Settings disables **Install CLI** and explains that the App Store build
      cannot install a command-line tool; **Copy skill** still works.
- [ ] The app makes no request to `github.com` when it starts. The channel test
      and the hidden control are the repository evidence; a network capture is
      the release evidence.
- [ ] The version shown in the app matches the App Store Connect version.

If the build does not show the App Store copy, stop. It is a direct-channel
build and will check the GitHub feed.

## 4. Upload and submit

The existing `1.0.0` submission is not touched by the build script. Use
`asc status --app 6839144373` before changing anything; do not cancel or replace
a submission without an explicit decision to do so.

For a new or replacement build:

1. Build and verify the signed `.pkg` with `scripts/mas-build.sh`.
2. Upload it with the App Store Connect CLI:
   ```bash
   asc builds upload \
     --app 6839144373 \
     --pkg "release/mas/Worktree-Cleaner-<version>-<build>.pkg" \
     --version "<version>" \
     --build-number "<build>" \
     --wait
   ```
3. Attach it to the existing version or create the next version in App Store
   Connect:
   ```bash
   asc versions attach-build \
     --app 6839144373 \
     --version "<version>" \
     --platform MAC_OS \
     --build-number "<build>" \
     --wait
   ```
4. Use TestFlight for the smoke test, then submit the prepared version. The App
   Store delivers updates after approval; no GitHub release or `latest.json` is
   needed for this channel.

The build already in review before the channel split cannot be changed by source
edits. If it was built without `VITE_APP_CHANNEL=mas`, it still checks the
GitHub feed; do not assume the channel change reached it.

## 5. Release checklist

- [ ] The source commit is on `main`; the App Store marketing version is chosen
      separately and matches `MAS_VERSION`.
- [ ] `scripts/mas-build.sh` received `VITE_APP_CHANNEL=mas` through its wrapper.
- [ ] The `.pkg` and `.app` signatures verify.
- [ ] The sidecar check passed and Settings shows App Store-managed updates,
      no check control, and a disabled **Install CLI** button.
- [ ] The App Store Connect version and build number are correct.
- [ ] The build has passed TestFlight or the team's clean-Mac smoke test.
- [ ] The version is submitted, approved and released in App Store Connect.
