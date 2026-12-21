# Microsoft Store submission

This is the Store-specific half of `docs/RELEASE.md`. The Store route is
**MSIX**, not EXE/MSI. The Store installs and updates the package, so the app
makes no GitHub update request in this build.

## 1. Product and package identity

Partner Center product: `Worktree cleaner` (Store ID `9NQ17P2VKWDZ`).

The product identity is copied into `src-tauri/msix/Package.appxmanifest`:

| Manifest field | Value |
|---|---|
| `Package/Identity/Name` | `SayAll.Worktreecleaner` |
| `Package/Identity/Publisher` | `CN=522D728B-D37E-49C6-800D-758E9A083536` |
| `Package/Properties/PublisherDisplayName` | `SayAll` |
| `Package/Properties/DisplayName` | `Worktree cleaner` |
| Architecture | `x64` |

The package version is the product version with a fourth component: `1.0.0`
becomes `1.0.0.0`. A later Store update must use a higher four-part version.

## 2. Build the package

Build on Windows. The build has two steps:

```powershell
pnpm tauri:build:msix
pwsh ./scripts/build-msix.ps1
```

`pnpm tauri:build:msix` runs the normal Tauri build with
`VITE_APP_CHANNEL=microsoft-store` and `--no-bundle`. Tauri 2 has no MSIX bundle
target, so this produces `target/x86_64-pc-windows-msvc/release/worktree-cleaner.exe`
without an NSIS installer.

`scripts/build-msix.ps1` stages the executable, the `wtc.exe` CLI sidecar, licenses,
manifest and assets under `target/msix/layout`, replaces the manifest version with the package
version, and calls `winapp pack`. The output is:

```text
target/msix/Worktree-Cleaner_<version>_x64.msix
```

The `MSIX Store package` workflow (`.github/workflows/msix.yml`) runs both steps
on `windows-latest` and uploads the package as `msix-store`. It installs the
`winapp` CLI with `microsoft/setup-WinAppCli`.

The generated certificate from `winapp pack --generate-cert` signs the package
for validation only. It is not a release credential, must not be committed, and
is not used by the Store. Microsoft re-signs the package after certification.

## 3. Price and availability

The MSIX route supports a Store-managed price and scheduled changes.

- Pricing model: **Paid — one-time payment**
- Base price: **USD 0.99**
- Scheduled restore: **USD 1.99**
- Intended transition: **2027-02-03 00:00 UTC**, which is **08:00 China time**
  on 2027-02-03
- Markets: all available markets
- Discoverability: available and discoverable in the Store

The transition is two months after the 2026-12-03 setup date. If certification
publishes after that date, move the restore date forward so the 0.99 launch
window is not lost. A price change takes effect only after the submission is
published.

## 4. Store listing

Use the prepared copy in `artifacts/microsoft-store/listing-en.md` and
`listing-zh-CN.md` for the `en-US` and `zh-CN` listings.

Use the four Windows screenshots from the README set, already converted to
PNG under `artifacts/microsoft-store/screenshots/windows/`:

| Order | File | Page |
|---|---|---|
| 1 | `01-project.png` | Project |
| 2 | `02-scanning.png` | Scanning |
| 3 | `03-overview.png` | Overview |
| 4 | `04-cleanup-plan.png` | Cleanup plan |

They are 2360 x 1520. Do not upload the macOS screenshots.

The Store listing name is `Worktree cleaner`; the executable and installed
display name are `Worktree Cleaner`.

## 5. Partner Center submission

Complete the draft in this order:

1. **Pricing and availability**: Paid, 0.99, all markets, scheduled 1.99 at the
   UTC date above.
2. **Properties**: Developer tools / Utilities, privacy policy
   `https://github.com/GetSayAll/worktree-cleaner/blob/main/PRIVACY.md`,
   website and support links, publisher contact details, and the certification
   notes.
3. **Age ratings**: complete the IARC questionnaire for a developer tool with
   no user-generated content.
4. **Packages**: upload the MSIX, wait for `Validated`, and confirm the version
   and x64 architecture.
5. **Store listings**: add `en-US` and `zh-CN`, the description, features,
   screenshots and Store logos.
6. **Submission options**: add the certification notes and choose the publishing
   time.
7. Resolve every error and explain warnings, then select **Submit for
   certification**.

The submission is not complete until the overview shows **In certification**.

## 6. Certification checks

Run these on a clean Windows 10 22H2 machine and a clean Windows 11 x64 machine,
as a standard user:

- [ ] The MSIX installs from the Store with no developer certificate prompt.
- [ ] The Start menu entry and Apps & features entry show the product name,
      publisher and version.
- [ ] The app opens without a console window.
- [ ] The app scans a real repository and finds worktrees and artifacts.
- [ ] A path with a space and a non-ASCII character scans.
- [ ] A path longer than 260 characters is handled or reported.
- [ ] A repository on OneDrive or another synced folder scans.
- [ ] The Recycle Bin delete and restore pass works (D16).
- [ ] The app makes no GitHub update request; Settings says the Store owns
      updates and shows no check button.
- [ ] Uninstall removes the install directory and app data.
- [ ] WACK reports no failures.

MSIX relies on the Evergreen WebView2 runtime. Windows 11 includes it, and it is
normally present on Windows 10 22H2 through Edge. If a clean Windows 10 image
does not have it, the app cannot open; bundle the fixed WebView2 runtime before
submission rather than relying on a network install.

## 7. Updates after publication

The Store owns installation and updates. For every release:

1. Bump the version in `package.json` and the manifest build script will write
   the four-part package version.
2. Build and pack the new MSIX.
3. Upload it to a new submission in Partner Center.
4. Submit and wait for certification.
5. Install the certified build and run §6 again.

The direct GitHub build remains a separate channel and keeps D25. The Microsoft
Store MSIX build makes no release-feed request.

## 8. Historical EXE/MSI route

The abandoned EXE/MSI draft is not part of this release. EXE/MSI has no
Store-managed base price, so it cannot carry the 0.99 → 1.99 schedule. Do not
submit it.

## 9. References

- Microsoft Store publishing:
  <https://learn.microsoft.com/en-us/windows/apps/publish/>
- MSIX packaging:
  <https://learn.microsoft.com/en-us/windows/msix/package/create-app-package-with-makeappx-tool>
- WinApp CLI with Tauri:
  <https://learn.microsoft.com/en-us/windows/apps/dev-tools/winapp-cli/guides/tauri>
- MSIX app package requirements:
  <https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/app-package-requirements>
- Store pricing and availability:
  <https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/price-and-availability>
- Microsoft Store policies:
  <https://learn.microsoft.com/en-us/windows/apps/publish/store-policies>
