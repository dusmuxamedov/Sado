# Builds the Windows release artifacts locally (no GitHub Actions).
# Prerequisites: Rust stable, a linker (MSVC Build Tools or MinGW-w64), cargo.
# Optional MSI: install WiX v3 + cargo-wix; the script builds MSI when available.
param(
    [string]$Version = "0.1.0"
)
$ErrorActionPreference = "Continue"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

if (Test-Path "Cargo.toml") { $manifestVersion = (Select-String -Path "Cargo.toml" -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1).Matches.Groups[1].Value; if ($manifestVersion) { $Version = $manifestVersion } }

Write-Output "Building Sado Windows $Version (release)..."
cargo build -p sado-windows --release
if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }

$targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root "target" }
$exe = Join-Path $targetDir "release\sado.exe"
if (-not (Test-Path $exe)) { throw "sado.exe not found at $exe" }

$dist = Join-Path $root "dist"
New-Item -ItemType Directory -Force $dist | Out-Null
$pkg = Join-Path $dist "Sado-$Version-Windows-PC-x64"
if (Test-Path $pkg) { Remove-Item -Recurse -Force $pkg }
New-Item -ItemType Directory -Force $pkg | Out-Null
Copy-Item $exe (Join-Path $pkg "Sado.exe")
Copy-Item "LICENSE" (Join-Path $pkg "LICENSE")
Copy-Item "NOTICE" (Join-Path $pkg "NOTICE")
Copy-Item "THIRD_PARTY_NOTICES.md" (Join-Path $pkg "THIRD_PARTY_NOTICES.md")
Copy-Item "README.md" (Join-Path $pkg "README.md")
Copy-Item "docs\INSTALL_TRUST_GUIDE.md" (Join-Path $pkg "INSTALL_TRUST_GUIDE.md")
Copy-Item "assets\logo\sado-logo.svg" (Join-Path $pkg "sado-logo.svg")

$zipPath = Join-Path $dist "Sado-$Version-Windows-PC-x64.zip"
if (Test-Path $zipPath) { Remove-Item -Force $zipPath }
Compress-Archive -Path (Join-Path $pkg "*") -DestinationPath $zipPath -Force
Write-Output "Portable ZIP: $zipPath"

# Optional MSI (only if cargo-wix + WiX are installed).
$wix = Get-Command cargo-wix -ErrorAction SilentlyContinue
if (-not $wix) { $wix = Get-Command cargo-wix.exe -ErrorAction SilentlyContinue }
if ($wix) {
    Push-Location "apps\windows"
    try {
        cargo wix --nocapture --package sado-windows --output (Join-Path $dist "")
        Write-Output "MSI requested via cargo-wix (see dist)."
    } catch {
        Write-Warning "MSI build skipped/failed: $_"
    } finally { Pop-Location }
} else {
    Write-Output "MSI skipped: cargo-wix/WiX not installed (portable ZIP is ready)."
}

# Checksums for release artifacts (top-level exe + zip + optional msi).
$files = @()
$files += Get-ChildItem $dist -File | Where-Object { $_.Extension -in @(".zip", ".msi", ".apk") }
if ($files.Count -gt 0) {
    $lines = foreach ($f in $files) {
        $h = (Get-FileHash -Algorithm SHA256 -LiteralPath $f.FullName).Hash.ToLowerInvariant()
        "$h  $($f.Name)"
    }
    $sumFile = Join-Path $dist "SHA256SUMS.txt"
    $lines | Set-Content -LiteralPath $sumFile -Encoding ASCII
    Write-Output "SHA256SUMS.txt written: $sumFile"
}
Write-Output "Windows release done."
