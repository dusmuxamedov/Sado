# Builds the Android release APK locally (no GitHub Actions).
# Prerequisites:
#   * Rust stable + target aarch64-linux-android (rustup target add aarch64-linux-android)
#   * cargo-ndk (cargo install cargo-ndk) OR NDK clang env fallback
#   * JDK 17, Android SDK platform 35 / build-tools 35.0.0 / NDK 27.2.12479018
#   * Gradle 8.9 (or the committed wrapper) in PATH; ANDROID_HOME or LOCALAPPDATA\Android\Sdk
# Optional release signing environment variables (keystore stays outside the repo):
#   SADO_ANDROID_KEYSTORE, SADO_ANDROID_KEYSTORE_PASSWORD,
#   SADO_ANDROID_KEY_ALIAS, SADO_ANDROID_KEY_PASSWORD
param(
    [string]$Version = "0.1.0"
)
$ErrorActionPreference = "Continue"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

if (Test-Path "Cargo.toml") {
    $line = Select-String -Path "crates\app-core\Cargo.toml" -Pattern 'version.workspace\s*=\s*true'
    if ($line) {
        $v = (Select-String -Path "Cargo.toml" -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1)
        if ($v) { $Version = $v.Matches.Groups[1].Value }
    }
}

$sdk = $env:ANDROID_HOME
if (-not $sdk) { $sdk = $env:ANDROID_SDK_ROOT }
if (-not $sdk) { $sdk = Join-Path $env:LOCALAPPDATA "Android\Sdk" }
if (-not (Test-Path $sdk)) { throw "Android SDK not found. Set ANDROID_HOME." }
$ndk = $env:ANDROID_NDK_HOME
if (-not $ndk) {
    $candidate = Join-Path $sdk "ndk\27.2.12479018"
    if (Test-Path $candidate) { $ndk = $candidate } else {
        $ndk = Get-ChildItem (Join-Path $sdk "ndk") -Directory -ErrorAction SilentlyContinue | Sort-Object Name -Descending | Select-Object -First 1 -ExpandProperty FullName
    }
}
if (-not $ndk -or -not (Test-Path $ndk)) { throw "Android NDK not found. Set ANDROID_NDK_HOME." }
$env:ANDROID_NDK_HOME = $ndk
$env:ANDROID_NDK_ROOT = $ndk
if (-not $env:JAVA_HOME) {
    $java = Get-Command java -ErrorAction SilentlyContinue
    if ($java) { $env:JAVA_HOME = Split-Path -Parent (Split-Path -Parent $java.Source) }
}
if (-not $env:JAVA_HOME -or -not (Test-Path (Join-Path $env:JAVA_HOME "bin\java.exe"))) {
    throw "JDK 17 not found. Set JAVA_HOME."
}
if (-not $env:ANDROID_HOME) { $env:ANDROID_HOME = $sdk }

Write-Output "Building Android arm64-v8a Rust library..."
$cargoNdk = Get-Command cargo-ndk -ErrorAction SilentlyContinue
$jniDir = Join-Path $root "apps\android\app\src\main\jniLibs\arm64-v8a"
New-Item -ItemType Directory -Force $jniDir | Out-Null
if ($cargoNdk) {
    cargo ndk -t arm64-v8a -o "apps/android/app/src/main/jniLibs" build --release -p sado-core-bridge
    if ($LASTEXITCODE -ne 0) { throw "cargo ndk failed" }
} else {
    Write-Output "cargo-ndk not found; using NDK clang directly..."
    $tc = Join-Path $ndk "toolchains\llvm\prebuilt\windows-x86_64\bin"
    $cc = Join-Path $tc "aarch64-linux-android26-clang.cmd"
    $ar = Join-Path $tc "llvm-ar.exe"
    $ranlib = Join-Path $tc "llvm-ranlib.exe"
    $env:CC_aarch64_linux_android = $cc
    $env:AR_aarch64_linux_android = $ar
    $env:RANLIB_aarch64_linux_android = $ranlib
    $env:CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER = $cc
    cargo build --release --target aarch64-linux-android -p sado-core-bridge
    if ($LASTEXITCODE -ne 0) { throw "cargo build android failed" }
    $targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root "target" }
    $so = Join-Path $targetDir "aarch64-linux-android\release\libsado_core.so"
    if (-not (Test-Path $so)) { throw "libsado_core.so not found at $so" }
    Copy-Item $so (Join-Path $jniDir "libsado_core.so") -Force
}

Write-Output "Building Android release APK..."
$gradleBat = $env:SADO_GRADLE
if (-not $gradleBat -or -not (Test-Path $gradleBat)) {
    $gradleCmd = Get-Command gradle -ErrorAction SilentlyContinue
    if ($gradleCmd) { $gradleBat = $gradleCmd.Source }
}
if (-not $gradleBat -or -not (Test-Path $gradleBat)) {
    $gradleBat = Join-Path $root "apps\android\gradlew.bat"
}
if (-not (Test-Path $gradleBat)) { throw "Gradle not found; install Gradle 8.9 or run the wrapper." }
Push-Location "apps\android"
try {
    & $gradleBat assembleRelease --no-daemon
    if ($LASTEXITCODE -ne 0) { throw "gradle assembleRelease failed" }
} finally { Pop-Location }

$apkSrc = Join-Path $root "apps\android\app\build\outputs\apk\release\app-release.apk"
if (-not (Test-Path $apkSrc)) { throw "release APK not found: $apkSrc" }
if (-not (Test-Path $apkSrc) -or ((Get-Item $apkSrc).Length -lt 1000)) { throw "APK is empty" }

# Copy to dist with stable release name.
$dist = Join-Path $root "dist"
New-Item -ItemType Directory -Force $dist | Out-Null
$apkName = "Sado-$Version-Android-Phone-arm64.apk"
$apkOut = Join-Path $dist $apkName
Copy-Item $apkSrc $apkOut -Force

# Sign outside Gradle if Gradle produced an unsigned APK and signing env is present.
$apksigner = Join-Path $sdk "build-tools\35.0.0\apksigner.bat"
if ($env:SADO_ANDROID_KEYSTORE -and (Test-Path $apksigner)) {
    $alreadySigned = $false
    try {
        & $apksigner verify --print-certs $apkOut *> $null
        $alreadySigned = ($LASTEXITCODE -eq 0)
    } catch { }
    if (-not $alreadySigned) {
        & $apksigner sign --ks $env:SADO_ANDROID_KEYSTORE --ks-key-alias $env:SADO_ANDROID_KEY_ALIAS --ks-pass "pass:$env:SADO_ANDROID_KEYSTORE_PASSWORD" --key-pass "pass:$env:SADO_ANDROID_KEY_PASSWORD" --out $apkOut $apkOut
        if ($LASTEXITCODE -ne 0) { throw "apksigner sign failed" }
    }
    Write-Output "APK signature:"
    & $apksigner verify --print-certs $apkOut
}

# Merged manifest permissions audit (source of truth for the built artifact).
$aapt2 = Join-Path $sdk "build-tools\35.0.0\aapt2.exe"
if (Test-Path $aapt2) {
    Write-Output "Merged APK permissions:"
    & $aapt2 dump permissions $apkOut
    $perms = (& $aapt2 dump permissions $apkOut) -join "`n"
    $forbidden = @("READ_SMS","RECEIVE_SMS","SEND_SMS","READ_CONTACTS","READ_CALL_LOG","CALL_PHONE","ACCESS_FINE_LOCATION","ACCESS_COARSE_LOCATION","CAMERA","READ_MEDIA_","MANAGE_EXTERNAL_STORAGE","QUERY_ALL_PACKAGES","REQUEST_INSTALL_PACKAGES","READ_PHONE_STATE","BIND_ACCESSIBILITY_SERVICE","RECEIVE_BOOT_COMPLETED")
    foreach ($f in $forbidden) { if ($perms -match $f) { throw "Forbidden permission present in built APK: $f" } }
}

# Update SHA256SUMS.txt for release artifacts.
$lines = @()
foreach ($f in (Get-ChildItem $dist -File | Where-Object { $_.Extension -in @(".zip", ".apk", ".msi") })) {
    $h = (Get-FileHash -Algorithm SHA256 -LiteralPath $f.FullName).Hash.ToLowerInvariant()
    $lines += "$h  $($f.Name)"
}
$lines | Set-Content -LiteralPath (Join-Path $dist "SHA256SUMS.txt") -Encoding ASCII
Write-Output "APK copied to $apkOut"
Write-Output "SHA256SUMS.txt updated."
Write-Output "Android release build done."
