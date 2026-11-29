# Mac App Store release

This is the App Store half of `docs/RELEASE.md`. It covers the build contract,
the signing and upload checks, and the submission flow. The signing and
packaging pipeline itself lives with the team's Apple credentials; it is not a
GitHub Actions workflow in this repository.

The App Store owns installation and updates for this channel. The bundle must
carry `VITE_APP_CHANNEL=mas`; then Settings hides the update check, and the app
makes no request to the GitHub release feed. A build without that channel keeps
the direct update path and must not be submitted as the App Store build.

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

Use the team's existing MAS packaging pipeline. The only new requirement from
this repository is the channel:

```bash
# If the pipeline starts Tauri directly:
node scripts/build-channel.mjs mas --config <mas-config>

# If the pipeline invokes `pnpm build` itself, set the variable for the whole
# process instead:
VITE_APP_CHANNEL=mas <mas-build-command>
```

The variable must be present before the nested `pnpm build` runs. Tauri's
`beforeBuildCommand` cannot set it from the MAS config.

Build the signed `.app`, then package the App Store `.pkg` with the MAS signing
identity and provisioning profile. The artifact should use the version in
`package.json`, `src-tauri/tauri.conf.json` and the workspace `Cargo.toml`; set a
new App Store Connect build number in the MAS pipeline, because a reused build
number is rejected.

## 3. Verify before upload

- [ ] The bundle identifier is `com.getsayall.worktree-cleaner`.
- [ ] `codesign --verify --deep --strict` accepts the `.app`.
- [ ] `codesign -d --entitlements :-` shows the App Store entitlement set used
      by the team's MAS pipeline.
- [ ] `pkgutil --check-signature` accepts the `.pkg`.
- [ ] The app opens on a clean Mac and Settings says **Updates are delivered by
      the App Store**.
- [ ] Settings has no **Check for updates** button.
- [ ] The app makes no request to `github.com` when it starts. The channel test
      and the hidden control are the repository evidence; a network capture is
      the release evidence.
- [ ] The version shown in the app matches the App Store Connect version.

If the build does not show the App Store copy, stop. It is a direct-channel
build and will check the GitHub feed.

## 4. Upload and submit

1. Create the new version in App Store Connect for the existing app record.
2. Upload the signed `.pkg` with the team's upload key or Transporter.
3. Wait for processing, add the build to TestFlight if the team wants a smoke
   test, then attach it to the version.
4. Fill in What's New, screenshots and review notes if they changed.
5. Submit for review. The App Store delivers updates after approval; no GitHub
   release or `latest.json` is needed for this channel.

The build already in review before the channel split cannot be changed by source
edits. If it was built without `VITE_APP_CHANNEL=mas`, remove it from review or
replace it after confirming the behavior; do not assume the channel change
reached the submitted binary.

## 5. Release checklist

- [ ] The source tag is on `main` and matches the version in all manifests.
- [ ] The MAS pipeline received `VITE_APP_CHANNEL=mas`.
- [ ] The `.pkg` and `.app` signatures verify.
- [ ] Settings shows App Store-managed updates and no check control.
- [ ] The App Store Connect version and build number are correct.
- [ ] The build has passed TestFlight or the team's clean-Mac smoke test.
- [ ] The version is submitted, approved and released in App Store Connect.
