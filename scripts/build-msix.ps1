# Build the Store MSIX from the already-built Tauri executable.
#
# The Store owns installation and updates for this route. The package is signed
# with a generated development certificate only so it can be validated locally;
# Partner Center re-signs the package with a Microsoft certificate after
# certification. Never publish the generated certificate or keep it in the
# repository.

param(
  [string]$Executable = "worktree-cleaner.exe"
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
$Target = Join-Path $Root "target\x86_64-pc-windows-msvc\release"
$StageRoot = Join-Path $Root "target\msix"
$Layout = Join-Path $StageRoot "layout"
$Exe = Join-Path $Target $Executable

if (-not (Test-Path $Exe)) {
  throw "The Tauri build did not produce $Exe. Run pnpm tauri:build:msix first."
}

$Package = Get-Content (Join-Path $Root "package.json") -Raw | ConvertFrom-Json
$Version = [string]$Package.version
$MsixVersion = if ($Version -match '^\d+\.\d+\.\d+$') { "$Version.0" } else { $Version }

if (Test-Path $Layout) {
  Remove-Item -Recurse -Force $Layout
}
New-Item -ItemType Directory -Force -Path $Layout | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $Layout "Assets") | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $Layout "resources") | Out-Null

Copy-Item $Exe $Layout
# The desktop app installs this bundled CLI; it must sit next to the main
# executable inside the package.
$Cli = Join-Path $Target "wtc.exe"
if (-not (Test-Path $Cli)) {
  throw "The Tauri build did not produce the bundled CLI at $Cli. Run pnpm tauri:build:msix first."
}
Copy-Item $Cli $Layout
Copy-Item (Join-Path $Root "src-tauri\msix\Package.appxmanifest") $Layout
Copy-Item (Join-Path $Root "src-tauri\msix\Assets\*") (Join-Path $Layout "Assets")

# The bundle resources are legal files rather than runtime data. Keep them in
# the package so the Store listing and the installed tree carry the same notices.
Copy-Item (Join-Path $Root "LICENSE") $Layout
Copy-Item (Join-Path $Root "ATTRIBUTION.md") $Layout
Copy-Item (Join-Path $Root "public\licenses\*") (Join-Path $Layout "resources")
Copy-Item (Join-Path $Root "public\fonts\LICENSE-*") (Join-Path $Layout "resources")

$ManifestPath = Join-Path $Layout "Package.appxmanifest"
$Manifest = Get-Content $ManifestPath -Raw
# Replace only the Identity version. A broad Version="..." replacement also
# rewrites TargetDeviceFamily MinVersion and produces an invalid package.
$Manifest = [regex]::Replace(
  $Manifest,
  '(<Identity\b[^>]*\bVersion=")[^"]+(")',
  ('${1}' + $MsixVersion + '${2}')
)
Set-Content -Path $ManifestPath -Value $Manifest -Encoding utf8

$Output = Join-Path $StageRoot "Worktree-Cleaner_${Version}_x64.msix"
if (Test-Path $Output) {
  Remove-Item -Force $Output
}

& winapp pack $Layout `
  --manifest $ManifestPath `
  --executable $Executable `
  --output $Output `
  --generate-cert

if ($LASTEXITCODE -ne 0) {
  throw "winapp pack failed with exit code $LASTEXITCODE"
}
if (-not (Test-Path $Output)) {
  throw "winapp pack did not create $Output"
}

$Hash = (Get-FileHash -Algorithm SHA256 -Path $Output).Hash.ToLowerInvariant()
Write-Host "MSIX: $Output"
Write-Host "Version: $MsixVersion"
Write-Host "SHA-256: $Hash"
