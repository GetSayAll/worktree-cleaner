# Microsoft Store submission

This is the Store-specific half of `docs/RELEASE.md`. It records the route, the
build variant, the signing requirement, the package URL, and the checks that
Microsoft certification cannot perform for us.

The route is **EXE/MSI**, not MSIX. Microsoft Store accepts an NSIS `setup.exe`
as an EXE app. It does not update EXE/MSI apps, so the Store build keeps the
GitHub update path in D25. A later move to MSIX would replace D25, because the
Store would then own installation and updates.

## 1. What is still external

These are prerequisites a repository change cannot supply:

- A Microsoft Partner Center developer account, either Individual or Company.
  The current onboarding flow has no registration fee; a Company account still
  needs a DUNS ID or business registration documents and public contact details.
- An Authenticode code-signing identity. Store policy 10.2.9 requires the
  installer and every PE file inside it to be signed by a CA in the Microsoft
  Trusted Root Program. The Tauri updater `.sig` is not Authenticode.
- A versioned, immutable HTTPS URL for the signed Store installer. Microsoft
  Store downloads the package from this URL at install time.
- Store listing images, listing copy in the supported languages, an age rating,
  a privacy policy URL, and support contact details.
- A person to submit the package and to install the certified result.

## 2. Build the Store package

Build on Windows with:

```powershell
pnpm tauri:build:store
```

The script sets `VITE_APP_CHANNEL=microsoft-store` for the whole Tauri build.
That channel still checks the GitHub release feed, because Microsoft Store does
not update EXE/MSI apps. It is not a store-managed update build.

The command uses `src-tauri/tauri.windows.store.conf.json`, which differs from
the direct-download build in three ways:

- `webviewInstallMode` is `offlineInstaller`, so the package is standalone and
  does not download WebView2 during installation.
- `createUpdaterArtifacts` is `false`; the Store package is not the updater
  package.
- `displayLanguageSelector` is `false`; a silent install shows no language
  dialog.

The Windows config also carries `src-tauri/windows/uninstall-hooks.nsh`. A silent
uninstall, which is what the Store runs, removes the app's own settings and audit
log; an interactive uninstall keeps Tauri's checkbox and its choice. The hook is
in the shared Windows config so that the updater package carries the same
uninstaller.

The output is:

```text
target/x86_64-pc-windows-msvc/release/bundle/nsis/Worktree-Cleaner_<version>_x86_64-setup.exe
```

This is the normal installer. If Tauri emits a separate `bundle/nsis-updater`
copy, do not submit that file; the normal `bundle/nsis` installer is the Store
package. In the current Tauri output it is also the source of the updater asset.

## 3. Sign it

Store policy 10.2.9 is enforced at certification. A certificate thumbprint or a
`signCommand` in the shared Windows config is required. The command must
time-stamp the signature; with `certificateThumbprint`, set `timestampUrl` as
well.

Put the signing configuration in the shared `tauri.windows.conf.json`, not only
in the Store overlay. The updater package is built from the shared config, and a
Store-installed app that updates through GitHub must not replace a signed binary
with an unsigned one.

Tauri signs:

- the application binary;
- the NSIS installer;
- the NSIS uninstaller;
- NSIS plugins and PE resources that are part of the bundle.

After the build, verify the installer and the installed files:

```powershell
signtool verify /pa /all "target\x86_64-pc-windows-msvc\release\bundle\nsis\Worktree-Cleaner_<version>_x86_64-setup.exe"
Get-ChildItem "$env:LOCALAPPDATA\Worktree Cleaner" -Recurse -Include *.exe,*.dll |
  Get-AuthenticodeSignature |
  Where-Object Status -ne "Valid"
```

The second command should print nothing after the app has been installed. If it
prints a file, that file cannot be in a Store package until it is signed.

Never commit a certificate, a private key, a PFX password, or a signing-service
token. The CI job reads them from the `windows-release` environment.

## 4. Package URL

Microsoft Store downloads the EXE from the URL supplied in Partner Center. The
URL and the file have rules:

- HTTPS only.
- Include the version in the path, for example
  `https://downloads.example.com/worktree-cleaner/0.4.0/Worktree-Cleaner_0.4.0_windows_x86_64-setup.exe`.
- The file behind a submitted URL must not change. To ship a new build, upload
  it under a new versioned path and submit that URL.
- The host must be reliable in every market where the app is listed. GitHub
  Releases is technically HTTPS, but it is not a CDN and is not reliable in
  every market. Use object storage with immutability or a CDN in front of it.

The GitHub release and the Store package deliver the same application. The
Store package is built with the Store config, including the offline WebView2
installer; the GitHub release's normal installer uses the bootstrapper.
`latest.json` must continue to point at `-updater-setup.exe`; the Store package
is the normal `-setup.exe`. `scripts/release-assets.mjs` keeps those names apart.

## 5. Partner Center submission

The exact Partner Center labels can change; these are the fields that matter:

| Section | Value |
|---|---|
| Product type | EXE or MSI app |
| Name | `Worktree cleaner` (reserve it first) |
| Pricing | Free |
| Category | Developer tools |
| Markets | All, or the markets where the update feed and download host are reachable |
| Age rating | Complete the IARC questionnaire; this is a developer tool with no user-generated content |
| Privacy policy | A public URL for `PRIVACY.md` |
| Support | A public URL or contact address; GitHub Issues is acceptable if it is reachable in the listed markets |
| License terms | GPL-3.0-only, with a link to the source repository |
| Package URL | The signed Store `-setup.exe` |
| Installer parameters | `/S` |
| Architecture | `x64` |
| Languages | `en-US` and `zh-CN` |

The app name, the Store publisher display name and `bundle.publisher`
(`GetSayAll`) should agree. The Add/Remove Programs entry is built from those
names.

The requested listing name is `Worktree cleaner`. The installed product name is
`Worktree Cleaner`, from `bundle.productName`. Partner Center recommends that the
listing and the package use the same name; changing `productName` is a separate
migration because it changes install paths, Start menu entries and registry keys
for existing users.

Store screenshots must be captured from the Windows build. On `main`, the
top-level images under `docs/screenshots/` are macOS captures and the Windows
set is under `docs/screenshots/windows/`; the Windows set uses the Chinese UI.
Use the Windows set, not the macOS set. The current scanning image shows an
internal path, so recapture that page with a demo path before upload.

## 6. Notes for certification

Store testers need a repository to scan and a reason to trust a tool that deletes
directories. Keep the 2,000-character note practical:

- The app needs no account or sign-in.
- Any local Git repository is a valid test target. The scan is read-only.
- Artifact directories are moved to the Recycle Bin after confirmation.
- A worktree removal is permanent and uses Git's worktree API; the confirmation
  says so.
- The app checks the GitHub Releases feed automatically at launch and when the
  reader asks it to check in Settings. A failed check leaves the app working.
  There is no telemetry.
- The installer includes the WebView2 offline runtime, so it works without a
  network connection.
- The app changes no Windows settings, installs no secondary application, and
  writes only its own log and settings.

## 7. Certification checks

Run these on a clean Windows 10 22H2 machine and a clean Windows 11 x64 machine,
as a standard user:

- [ ] `setup.exe /S` finishes with no window and no UAC prompt.
- [ ] The Start menu entry and the Apps & features entry are present, with the
      product name, publisher and version.
- [ ] An offline machine with no WebView2 runtime installs and opens the app.
- [ ] The app scans a real repository and finds worktrees and artifacts.
- [ ] A path with a space and a non-ASCII character scans.
- [ ] A path longer than 260 characters is handled or reported.
- [ ] A repository on OneDrive or another synced folder scans.
- [ ] The Recycle Bin delete and restore pass works (D16).
- [ ] No terminal window opens at install or at launch.
- [ ] Silent uninstall leaves no install directory, Start menu shortcut, app
      data or installer registry key.
- [ ] `signtool verify /pa /all` accepts the installer and the installed PE
      files.
- [ ] The Windows App Certification Kit (WACK) reports no failures.

## 8. Updates after publication

Microsoft Store does not update EXE/MSI apps. Existing users receive updates
through the GitHub feed, and Microsoft allows in-app updates for apps submitted
under policy 10.2.9.

For every release:

1. Bump the version in the manifests.
2. Build and sign the normal Store installer and the direct updater installer.
3. Publish the draft GitHub release with both Windows files.
4. Upload the normal installer to a new immutable Store URL.
5. Submit the new URL in Partner Center.
6. Install the newly certified build and run §7 again.

The Store may keep a certified copy of an older package. The listing is only as
current as the last URL submitted, even when the app itself has already updated
through GitHub.

## 9. If the route changes to MSIX

MSIX is a different product decision, not a packaging detail:

- Tauri 2 has no MSIX target. The package needs `makeappx` or the MSIX Packaging
  Tool plus an AppxManifest.
- Package Identity must match the Partner Center name and publisher.
- The package needs `runFullTrust` and a WebView2 external dependency.
- The Store signs and updates the package. The Tauri updater must be disabled,
  or it will install an NSIS copy beside the Store copy.
- App data may be virtualized; settings and the audit log need a migration path.
- An existing NSIS installation can coexist with the MSIX package. Microsoft
  documents the `desktopAppMigration` and uninstall path for that case.

Do not mix the two routes in one submission. The EXE/MSI route in this document
keeps D25; the MSIX route replaces it.

## 10. References

- Microsoft Store publishing:
  <https://learn.microsoft.com/en-us/windows/apps/publish/>
- MSI/EXE app submission:
  <https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msi/create-app-submission>
- MSI/EXE certification:
  <https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msi/app-certification-process>
- MSI/EXE updates:
  <https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msi/publish-update-to-your-app-on-store>
- Microsoft Store policies (10.2.9):
  <https://learn.microsoft.com/en-us/windows/apps/publish/store-policies>
- Partner Center account:
  <https://learn.microsoft.com/en-us/windows/apps/publish/partner-center/open-a-developer-account>
- Company verification:
  <https://learn.microsoft.com/en-us/windows/apps/publish/store-business-verification-reqs>
- Tauri Windows installer:
  <https://v2.tauri.app/distribute/windows-installer/>
- Tauri Windows code signing:
  <https://v2.tauri.app/distribute/sign/windows/>
