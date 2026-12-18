<#
.SYNOPSIS
  Builds the Unlink desktop app and its Windows installer (one setup .exe, driver included).
.DESCRIPTION
  1. builds and tests the SteamVR driver (scripts/build-driver.ps1); it is always the x64 driver,
     because SteamVR itself is x64 even on Windows on ARM,
  2. copies the driver package next to the app so the installer carries it,
  3. builds the web front end and the Tauri app, then the NSIS installer:
     target\app\<triple>\release\bundle\nsis\Unlink_<version>_<x64|arm64>-setup.exe
  Needs Visual Studio (C++; the ARM64 build tools for -Arch arm64), Rust, Node.js.
.PARAMETER Arch
  x64 (default) or arm64. arm64 needs `rustup target add aarch64-pc-windows-msvc`.
.PARAMETER NoBundle
  Build only the executable, no installer.
#>
param(
  [ValidateSet('x64', 'arm64')] [string] $Arch = 'x64',
  [switch] $NoBundle
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$package = Join-Path $root 'target\driver-package'
& (Join-Path $PSScriptRoot 'build-driver.ps1') -Out (Join-Path $root 'target\driver-build') -Install $package
if ($LASTEXITCODE -ne 0) { throw 'driver build failed' }
$dest = Join-Path $root 'app\src-tauri\driver-pack'
if (Test-Path $dest) { Remove-Item -Recurse -Force $dest }
New-Item -ItemType Directory -Force $dest | Out-Null
Copy-Item -Recurse (Join-Path $package 'unlink') (Join-Path $dest 'unlink')
$env:CARGO_TARGET_DIR = Join-Path $root 'target\app'
$tauriArgs = @('build')
if ($Arch -eq 'arm64') { $tauriArgs += @('--target', 'aarch64-pc-windows-msvc') }
if ($NoBundle) { $tauriArgs += '--no-bundle' } else { $tauriArgs += @('--bundles', 'nsis') }
Push-Location (Join-Path $root 'app')
try {
  npm ci
  if ($LASTEXITCODE -ne 0) { throw 'npm ci failed' }
  npm run tauri -- @tauriArgs
  if ($LASTEXITCODE -ne 0) { throw 'app build failed' }
} finally { Pop-Location }
