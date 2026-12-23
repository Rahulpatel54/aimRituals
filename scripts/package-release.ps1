[CmdletBinding()]
param(
    [string]$RepoUrl = "https://github.com/aaluMotaBhaalu/aimRituals",
    [switch]$Build
)

$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root

$cargoToml = Get-Content (Join-Path $Root "Cargo.toml") -Raw
if ($cargoToml -match '(?m)^version\s*=\s*"([^"]+)"') {
    $Version = $Matches[1]
} else {
    throw "Could not parse package version from Cargo.toml"
}

if ($Build) {
    Write-Host "Building AimRituals v$Version release binary..."
    cargo build --release --offline
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build --release failed with exit code $LASTEXITCODE"
    }
}

$ExePath = Join-Path $Root "target\release\aimrituals.exe"
if (-not (Test-Path $ExePath)) {
    throw "Release binary not found at $ExePath. Run 'cargo build --release' or pass -Build."
}

$DistDir = Join-Path $Root "dist"
New-Item -ItemType Directory -Force -Path $DistDir | Out-Null

$ZipName = "AimRituals-v$Version-win64-portable.zip"
$ZipPath = Join-Path $DistDir $ZipName
$StageRoot = Join-Path $DistDir "_portable_stage"
$StageApp = Join-Path $StageRoot "AimRituals"

if (Test-Path $StageRoot) {
    Remove-Item -Recurse -Force $StageRoot
}
New-Item -ItemType Directory -Force -Path $StageApp | Out-Null

Copy-Item $ExePath (Join-Path $StageApp "aimrituals.exe")
foreach ($doc in @("README.md", "RELEASE_NOTES.md", "LICENSE")) {
    $src = Join-Path $Root $doc
    if (Test-Path $src) {
        Copy-Item $src (Join-Path $StageApp $doc)
    }
}

$ExeHash = (Get-FileHash $ExePath -Algorithm SHA256).Hash.ToLowerInvariant()
$ExeSizeMiB = [math]::Round((Get-Item $ExePath).Length / 1MB, 2)

$FirstLaunchGuide = @"
AimRituals v$Version (Portable Windows x64)
===========================================

1. QUICK START
   Double-click aimrituals.exe to launch immediately.
   No installation or external asset folder is required.

2. KEYBOARD SHORTCUTS
   Esc          Pause / Resume / Back
   F3           Cycle FPS & telemetry overlay (displays in 3D arena)
   F11 / Alt+Enter  Toggle borderless fullscreen
   Alt+1..4     Switch Arena Theme | Alt+P Pattern | Alt+K Sky | Alt+V Enclosure

3. LOCAL DATA & LOGS
   Profiles, crosshairs, routines, settings, session history, and crash logs are stored at:
   %APPDATA%\AimRituals\

4. WINDOWS 10 WEBVIEW2 NOTE
   Windows 11 includes Microsoft Edge WebView2 by default.
   If WebView2 is missing on an older Windows 10 PC, AimRituals will alert you at startup
   and open Microsoft's official WebView2 download page when requested.

5. WINDOWS SMARTSCREEN NOTE (UNSIGNED BINARY)
   If Windows Defender SmartScreen displays "Windows protected your PC", verify the
   aimrituals.exe SHA-256 hash below, then click "More info" -> "Run anyway".
   aimrituals.exe SHA-256: $ExeHash ($ExeSizeMiB MiB)

6. TROUBLESHOOTING
   In AimRituals, open Settings -> About to use "OPEN LOGS FOLDER" or "COPY SYSTEM INFO".
   Full controls & game list: see README.md.
"@
Set-Content -Path (Join-Path $StageApp "FIRST_LAUNCH.txt") -Value $FirstLaunchGuide -Encoding UTF8

if (Test-Path $ZipPath) {
    Remove-Item -Force $ZipPath
}
Compress-Archive -Path $StageApp -DestinationPath $ZipPath -CompressionLevel Optimal
Remove-Item -Recurse -Force $StageRoot

$ZipHash = (Get-FileHash $ZipPath -Algorithm SHA256).Hash.ToLowerInvariant()
$ZipSizeMiB = [math]::Round((Get-Item $ZipPath).Length / 1MB, 2)
Write-Host "Created portable ZIP: $ZipPath ($ZipSizeMiB MiB, sha256=$ZipHash)"

$StandaloneExeName = "AimRituals-v$Version-win64.exe"
$StandaloneExePath = Join-Path $DistDir $StandaloneExeName
Copy-Item $ExePath $StandaloneExePath -Force
Write-Host "Created standalone EXE: $StandaloneExePath ($ExeSizeMiB MiB, sha256=$ExeHash)"

# Build Inno Setup installer if ISCC.exe is installed
$IsccCandidates = @(
    (Get-Command "iscc" -ErrorAction SilentlyContinue | ForEach-Object { $_.Source }),
    "C:\Program Files (x86)\Inno Setup 6\ISCC.exe",
    "C:\Program Files\Inno Setup 6\ISCC.exe"
) | Where-Object { $_ -and (Test-Path $_) }

$SetupName = "aimrituals-setup-v$Version-win64.exe"
$SetupPath = Join-Path $DistDir $SetupName
$SetupHash = $null

if ($IsccCandidates.Count -gt 0) {
    $Iscc = $IsccCandidates[0]
    Write-Host "Compiling Windows installer via $Iscc..."
    & $Iscc "/DAppVersion=$Version" (Join-Path $Root "packaging\AimRituals.iss")
    if ($LASTEXITCODE -ne 0) {
        throw "Inno Setup compiler failed with exit code $LASTEXITCODE"
    }
    if (Test-Path $SetupPath) {
        $SetupHash = (Get-FileHash $SetupPath -Algorithm SHA256).Hash.ToLowerInvariant()
        $SetupSizeMiB = [math]::Round((Get-Item $SetupPath).Length / 1MB, 2)
        Write-Host "Created installer: $SetupPath ($SetupSizeMiB MiB, sha256=$SetupHash)"
    }
} else {
    Write-Host "Inno Setup 6 (ISCC.exe) not found locally; skipped compiling $SetupName."
}

# Emit SHA256SUMS.txt for all shipped artifacts
$SumLines = @(
    "$ZipHash *$ZipName",
    "$ExeHash *$StandaloneExeName"
)
if ($SetupHash) {
    $SumLines += "$SetupHash *$SetupName"
}
$SumLines += "$ExeHash *aimrituals.exe"
$SumsPath = Join-Path $DistDir "SHA256SUMS.txt"
Set-Content -Path $SumsPath -Value ($SumLines -join "`r`n") -Encoding ASCII
Write-Host "Wrote checksums: $SumsPath"

# Stage populated package manager manifests in dist/manifests/
$DistManifests = Join-Path $DistDir "manifests"
New-Item -ItemType Directory -Force -Path (Join-Path $DistManifests "winget") | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $DistManifests "scoop") | Out-Null

$InstallerShaForManifest = if ($SetupHash) { $SetupHash } else { "<FILL_INSTALLER_SHA256_WHEN_BUILT_IN_CI>" }
Get-ChildItem (Join-Path $Root "packaging\manifests\winget\*.yaml") | ForEach-Object {
    $text = (Get-Content $_.FullName -Raw) `
        -replace '\$\{VERSION\}', $Version `
        -replace '\$\{REPO_URL\}', $RepoUrl `
        -replace '\$\{PORTABLE_ZIP_SHA256\}', $ZipHash `
        -replace '\$\{INSTALLER_EXE_SHA256\}', $InstallerShaForManifest
    Set-Content -Path (Join-Path $DistManifests "winget\$($_.Name)") -Value $text -Encoding UTF8
}

$scoopTemplate = Get-Content (Join-Path $Root "packaging\manifests\scoop\aimrituals.json") -Raw
$scoopPopulated = $scoopTemplate `
    -replace '\$\{VERSION\}', $Version `
    -replace '\$\{REPO_URL\}', $RepoUrl `
    -replace '\$\{PORTABLE_ZIP_SHA256\}', $ZipHash
Set-Content -Path (Join-Path $DistManifests "scoop\aimrituals.json") -Value $scoopPopulated -Encoding UTF8
Write-Host "Populated Winget & Scoop manifests under $DistManifests"
