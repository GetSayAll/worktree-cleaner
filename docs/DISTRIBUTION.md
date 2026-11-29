# Distribution channels

The project has one source and three delivery channels. `main` is the only
source branch; a release tag names the commit every channel builds from. A
channel is a build profile plus, where automated, a protected CI environment —
not a long-lived branch.

| Channel | Build | Update check | Signing credentials |
|---|---|---|---|
| Direct GitHub | macOS DMG, Windows NSIS | GitHub `latest.json` | Developer ID and notary key; updater private key |
| Mac App Store | signed `.app` / `.pkg` | none; App Store updates | Apple Distribution certificate and MAS provisioning profile; App Store Connect API key |
| Microsoft Store | offline-WebView2 NSIS EXE | GitHub `latest.json` | Authenticode certificate or signing service |

Microsoft Store EXE/MSI apps are not updated by the Store, so that build keeps
the GitHub update path. The Mac App Store build is updated by the App Store and
makes no update request.

## The three builds

### Direct GitHub

The default and the existing release route. macOS receives a universal,
notarized DMG plus the `.app.tar.gz` updater archive; Windows receives the NSIS
`-setup.exe` plus the `-updater-setup.exe` updater package. The public feed is
`latest.json`. No channel variable is required; an unset or `direct` value is
this build.

### Mac App Store

A macOS build submitted through App Store Connect and installed from the App
Store. The bundle must be built with `VITE_APP_CHANNEL=mas`. The App Store owns
installation and updates, so this build makes no release-feed request and
Settings shows no check button. The binary currently in review was submitted
before the channel split; source edits cannot change it. Verify the submitted
binary's update behavior, and build every later version with the `mas` channel.
The build, signing, upload and submission checklist is in `docs/MAS.md`.
`scripts/mas-build.sh` is the repository entry point; it takes the App Store
marketing version and build number as inputs, because the App Store line can be
ahead of the direct GitHub release.

### Microsoft Store

A Windows x64 EXE/MSI submission built as a per-user NSIS installer with the
offline WebView2 runtime and no language dialog. The bundle carries
`VITE_APP_CHANNEL=microsoft-store`. Microsoft Store distributes the package but
does not update EXE/MSI apps, so this build still checks `latest.json`; Settings
says so and the check button remains. The Store package is not the updater
package: `createUpdaterArtifacts` is off, and `latest.json` points at the direct
`-updater-setup.exe`.

## The build-time channel

The front end reads `VITE_APP_CHANNEL` at build time. It is one of:

- `direct` — the default when the variable is absent
- `mas` — the Mac App Store build
- `microsoft-store` — the Microsoft Store EXE/MSI build

The value is baked into the bundle by Vite. It is not a runtime setting.

Build commands:

```bash
# direct, the default
pnpm tauri build

# Microsoft Store, Windows
pnpm tauri:build:store

# Mac App Store: use the MAS signing and packaging pipeline and start it with
# VITE_APP_CHANNEL=mas, or run the wrapper with the MAS configuration.
node scripts/build-channel.mjs mas --config <mas-config>
```

`scripts/build-channel.mjs` sets `VITE_APP_CHANNEL` around the whole Tauri
process, so Tauri's nested `pnpm build` sees the same value.

## Update behavior

- `direct`: checks the GitHub feed at launch, installs the signed update, and
  restarts. This is D25.
- `microsoft-store`: still checks the GitHub feed. Microsoft Store does not
  update EXE/MSI apps, so the Store build would otherwise never update.
- `mas`: does not check the feed. Settings says the App Store delivers updates;
  the check button is hidden. A future MSIX build would behave the same way.

The channel-specific copy is in `src/i18n/en.ts` and `src/i18n/zh-CN.ts` under
`update`. `src/update.test.ts` covers direct, Microsoft Store, MAS and the
browser preview.

## Current state

| Channel | State on 2026-11-29 | Next action |
|---|---|---|
| Direct GitHub | v0.5.1 tag is cut; its draft release is waiting for the manual checks, and v0.4.0 is still the last published release | run the release checks, then publish the v0.5.1 draft |
| Mac App Store | submitted for review before the channel split; the submitted binary is unchanged by this source | confirm the submitted binary's update behavior; build every later version with the `mas` channel, as in `docs/MAS.md` |
| Microsoft Store | Store config, the unsigned CI build step and the channel-aware update path are ready; no signed Store package or submission is recorded in this repository | Authenticode-sign the package, host an immutable URL, submit it in Partner Center, and run WACK plus the clean-machine checks |

## Handling record

### 2026-11-29 — Store submission preparation

- Added `src-tauri/tauri.windows.store.conf.json`: NSIS only, offline WebView2,
  current-user install, no language dialog, no updater artifacts.
- Added `src-tauri/windows/uninstall-hooks.nsh` and wired it into both Windows
  configs. A silent uninstall removes this app's settings, logs and registry
  keys; an update (`/UPDATE`) is excluded, and an interactive uninstall keeps
  Tauri's checkbox.
- Taught `scripts/release-assets.mjs` to keep `bundle/nsis` and
  `bundle/nsis-updater` apart and to make `latest.json` point only at the signed
  updater installer.
- Added the Store installer build to CI and wrote `docs/MICROSOFT_STORE.md`, the
  Windows release checks and the manual Store checklist; updated `PRIVACY.md`.

### 2026-11-29 — channel-aware update checks

- Added `src/channel.ts`, `src/env.d.ts` and `scripts/build-channel.mjs`. The
  channel is `direct`, `mas` or `microsoft-store`, is set before Tauri starts,
  and reaches the nested Vite build; an unknown channel in the wrapper exits 64.
- Added the `managed` update phase and guards in `src/update.ts` and
  `src/main.ts`. MAS makes no feed request; direct and Microsoft Store still do.
- Added the channel-specific Settings hint and hid the check button for MAS and
  the browser preview.
- Added tests for the direct, MAS and Microsoft Store paths, plus D33 and this
  file.

### 2026-11-29 — 0.5.1 release draft

- Merged PR #12 and cut the 0.5.0 tag; its draft was discarded because the first
  release-asset pass omitted the Windows updater key from `latest.json`.
- Fixed `scripts/release-assets.mjs`: when Tauri emits only the normal NSIS
  installer, the signed bytes are published under both the installer and updater
  names. The v0.5.1 tag and draft were cut with that fix.
- Added `docs/MAS.md` and the 0.5.1 version bump. The v0.5.1 draft now has the
  macOS, Windows and `latest.json` assets; publishing waits for the manual checks
  in `docs/RELEASE.md`.

### Open

- MAS: wait for review, then confirm the submitted binary's update behavior. If
  it was built without `VITE_APP_CHANNEL=mas`, plan a replacement build or a
  withdrawal rather than assuming the source change reached it.
- Microsoft Store: rebuild with `pnpm tauri:build:store`, sign with Authenticode,
  publish the immutable URL, complete Partner Center submission, and run the
  clean Windows 10/11 and WACK checks.
- Direct: no distribution action; the release pipeline already builds the
  default channel.

## Secrets

Private keys and store API credentials never enter this repository. Public
values may:

- The Tauri updater public key in `src-tauri/tauri.conf.json` is public.
- The Microsoft publisher identity and package name are public.
- Apple certificates contain public material; the private keys do not.

Use protected GitHub Environments, restricted to release tags and with a
required reviewer:

- `mac-release` — Developer ID, notary key, notary key id/issuer, updater private key
- `mas-release` — Apple Distribution, MAS provisioning profile, App Store
  Connect API key
- `windows-release` — updater private key for the direct Windows build
- `microsoft-store-release` — Authenticode identity, and Partner Center
  credentials only if submission is automated

The notary key id and issuer id are environment secrets, not source values; the
workflow derives the encrypted `.p8` name from the key id at runtime.

Do not give the Microsoft Store job the updater or Apple keys. Do not give the
MAS job the Developer ID or updater keys. Pull requests never receive these
environments.

A build already submitted to the App Store cannot be changed by editing this
source. If it was built before this channel split, verify its update behavior
before relying on the no-request claim; future MAS builds must use
`VITE_APP_CHANNEL=mas`, or they will keep the direct update check and contradict
the privacy policy.

## Release rule

Every channel builds the same tagged commit. Store review may lag; the tag does
not move. A rejected build is fixed on `main` and released under a new tag. Store
listing text and screenshots may change in Partner Center or App Store Connect
without a new source tag.

`docs/RELEASE.md` covers the direct release. `docs/MAS.md` covers the Mac App
Store build and submission. `docs/MICROSOFT_STORE.md` covers the Microsoft Store
package.
