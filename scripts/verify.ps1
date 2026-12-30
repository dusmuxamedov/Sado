# Local verification (run from the repository root).
# Requires Rust (stable >= 1.85), Python 3, and (for the Android SDK check) the
# Android SDK command-line tools.
$ErrorActionPreference = "Continue"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

Write-Output "== cargo fmt check =="
cargo fmt --all -- --check
if ($LASTEXITCODE -ne 0) { throw "cargo fmt check failed" }
Write-Output "== cargo clippy =="
cargo clippy --workspace --all-targets -- -D warnings
if ($LASTEXITCODE -ne 0) { throw "cargo clippy failed" }
Write-Output "== cargo test =="
cargo test --workspace
if ($LASTEXITCODE -ne 0) { throw "cargo test failed" }
Write-Output "== network boundary / manifest / Kotlin audit =="
python scripts/check-network-boundary.py
if ($LASTEXITCODE -ne 0) { throw "network boundary audit failed" }
Write-Output "All local checks passed."
