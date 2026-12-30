# Sado artifact SHA-256 verification for Windows PowerShell 5.1+
# Usage:
#   .\scripts\verify-sha256.ps1 -File .\dist\Sado-0.1.0-android-arm64-v8a.apk
#   .\scripts\verify-sha256.ps1 -File .\dist\sado.exe -Expected <64-hex>
param(
    [Parameter(Mandatory = $true)][string]$File,
    [string]$Expected = ""
)
$ErrorActionPreference = "Stop"
if (-not (Test-Path $File)) { Write-Error "File not found: $File"; exit 1 }
$actual = (Get-FileHash -Algorithm SHA256 -LiteralPath $File).Hash.ToLowerInvariant()
if (-not $Expected) {
    $name = [System.IO.Path]::GetFileName($File)
    $dir = [System.IO.Path]::GetDirectoryName((Resolve-Path $File).Path)
    $sumFile = Join-Path $dir "SHA256SUMS.txt"
    if (Test-Path $sumFile) {
        $line = Get-Content -LiteralPath $sumFile | Where-Object { $_ -match ("\s" + [regex]::Escape($name) + "$") } | Select-Object -First 1
        if ($line) {
            $Expected = ($line -split '\s+')[0].ToLowerInvariant()
        }
    }
    if (-not $Expected) {
        $side = "$File.sha256"
        if (Test-Path $side) { $Expected = ((Get-Content -LiteralPath $side -Raw).Trim() -split '\s+')[0].ToLowerInvariant() }
    }
    if (-not $Expected) {
        Write-Output "SHA256($name) = $actual"
        Write-Output "No expected hash found in SHA256SUMS.txt or $name.sha256; compare manually."
        exit 0
    }
}
$Expected = $Expected.Trim().ToLowerInvariant()
if ($actual -eq $Expected) {
    Write-Output "OK  $File"
    Write-Output "SHA-256 matches: $actual"
    exit 0
} else {
    Write-Output "MISMATCH  $File"
    Write-Output "expected: $Expected"
    Write-Output "actual  : $actual"
    exit 1
}
