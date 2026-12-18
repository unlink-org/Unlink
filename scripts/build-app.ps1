<#
.SYNOPSIS
  Builds the Unlink desktop app and its Windows installer, driver included.
.DESCRIPTION
  1. builds and tests the SteamVR driver (scripts/build-driver.ps1),
  2. copies the driver package next to the app so the installer carries it,
  3. builds the web front end and the Tauri app.
  Needs Visual Studio (C++), Rust, Node.js. The installer itself (NSIS) is fetched by the Tauri
  tooling the first time; pass -NoBundle to build only the executable.
#>
param([switch]$NoBundle)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$package = Join-Path $root 'target\driver-package'
& (Join-Path $PSScriptRoot 'build-driver.ps1') -Out (Join-Path $root 'target\driver-build') -Install $package
if ($LASTEXITCODE -ne 0) { throw 'driver build failed' }
$dest = Join-Path $root 'app\src-tauri\driver-pack'
if (Test-Path $dest) { Remove-Item -Recurse -Force $dest }
New-Item -ItemType Directory -Force $dest | Out-Null
Copy-Item -Recurse (Join-Path $package 'unlink') (Join-Path $dest 'unlink')
Push-Location (Join-Path $root 'app')
try {
  npm ci
  if ($LASTEXITCODE -ne 0) { throw 'npm ci failed' }
  if ($NoBundle) { npm run tauri -- build --no-bundle } else { npm run tauri -- build }
  if ($LASTEXITCODE -ne 0) { throw 'app build failed' }
} finally { Pop-Location }
