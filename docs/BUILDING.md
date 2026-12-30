# Building Sado (Windows + Android)

GitHub Actions are intentionally not used in v0.1.0. Everything below runs locally.
The v0.1.0 release artifacts were built on Windows 11 x64 (i3-1215U, 7.7 GiB RAM) with:

- Rust 1.101.0 (`stable-x86_64-pc-windows-gnu`, edition 2024), WinLibs MinGW GCC 16.2
  (for the GNU linker/C dependencies such as bundled SQLite); MSVC Build Tools work too.
- Temurin JDK 17.0.21, Android command-line tools, `platforms;android-35`,
  `build-tools;35.0.0`, `ndk;27.2.12479018`, Gradle 8.9.
- Python 3.11 for `scripts/check-network-boundary.py`.

## Prerequisites

- **Windows build**: Rust (rustup, stable >= 1.85; edition 2024) and a C toolchain/linker
  (MSVC Build Tools 2022 + Windows SDK, or MinGW-w64 GCC). `cargo`, `rustfmt`, `clippy`.
- **Android build**: JDK 17, Android SDK (compileSdk 35), build-tools 35.0.0, NDK 27.2.12479018,
  Gradle 8.9 (or generate the wrapper with `gradle wrapper --gradle-version 8.9`), and the Rust
  `aarch64-linux-android` target (`rustup target add aarch64-linux-android`).
- **Audit**: Python 3.

Set environment variables as needed, e.g. on Windows:
`JAVA_HOME`, `ANDROID_HOME` (or `ANDROID_SDK_ROOT`), `ANDROID_NDK_HOME`, plus Rust in `PATH`.

## Workspace tests and audits

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
python scripts/check-network-boundary.py
# optional (requires network): cargo deny check ; cargo audit
```

`cargo test --workspace` covers text pipeline rules (scripts, foreign words, commands,
dictionary/snippets, spacing), storage (history opt-in + pruning, dictionary/snippets),
model-manager allowlist/manifest, stt-engine language choice + resampler, app-core pipeline.

## Windows build

```powershell
cargo build -p sado-windows --release
# zig-zag: the binary lands in target/release/sado.exe (or %CARGO_TARGET_DIR%/release/sado.exe)
.\target\release\sado.exe --version
.\target\release\sado.exe                # tray mode
.\target\release\sado.exe --settings      # on-demand settings UI (normally opened from tray)
```

`winres` embeds `apps/windows/assets/sado.ico` as the executable/tray resource; if the
resource compiler is missing the build continues and the tray uses a fallback system icon
(`cargo:warning` in build output).

For an isolated test data directory: set `SADO_DATA_DIR=C:\temp\sado-test` — models and SQLite
will live there.

Releases: `scripts/build-windows.ps1` builds, copies `sado.exe` + docs into `dist/`, creates a
portable ZIP and `SHA256SUMS.txt` (and an MSI if WiX/cargo-wix is available on the machine).
Windows binaries are currently unsigned; SignPath/EV code signing is a future step.

## Android build

### 1. Build the shared Rust library (arm64-v8a)

Either use `cargo-ndk`:

```powershell
cargo install cargo-ndk
$env:ANDROID_NDK_HOME = "$env:LOCALAPPDATA\Android\Sdk\ndk\27.2.12479018"
cargo ndk -t arm64-v8a -o apps/android/app/src/main/jniLibs build --release -p sado-core-bridge
# produces apps/android/app/src/main/jniLibs/arm64-v8a/libsado_core.so
```

or use `scripts/build-android.ps1`, which sets the NDK clang linker/CC/AR directly and copies
the `.so` into the same `jniLibs` directory. Keep `CARGO_TARGET_DIR` on a disk with free space.

### 2. Build the APK

```powershell
cd apps/android
.\gradlew.bat assembleRelease      # or: gradle assembleRelease
# output: app/build/outputs/apk/release/app-release.apk
```

- Only `arm64-v8a` is packaged (`abiFilters`).
- `minSdk = 26` (Android 8.0), `targetSdk = 35`.
- Release signing is read from environment variables (never from files in the repo):
  `SADO_ANDROID_KEYSTORE`, `SADO_ANDROID_KEYSTORE_PASSWORD`, `SADO_ANDROID_KEY_ALIAS`,
  `SADO_ANDROID_KEY_PASSWORD`.
  If they are absent, the release APK is unsigned; sign it with `apksigner` afterwards.
- Generate the release keystore once, outside the repository, and back it up (losing it breaks
  update continuity for users):

```powershell
keytool -genkeypair -v -keystore "$env:USERPROFILE\sado-signing\sado-release.jks" `
  -alias sado -keyalg RSA -keysize 4096 -validity 10000 -storepass <pass> -keypass <pass>
# publish the certificate SHA-256 fingerprint (not the keystore!) in release notes:
keytool -list -v -keystore <keystore> -alias sado | Select-String "SHA256"
```

- Verify the signed APK and merged permissions:

```powershell
apksigner verify --print-certs app\build\outputs\apk\release\app-release.apk
aapt2 dump permissions app\build\outputs\apk\release\app-release.apk
```

  `aapt2` permissions must match the manifest allowlist: RECORD_AUDIO, INTERNET,
  FOREGROUND_SERVICE, FOREGROUND_SERVICE_MICROPHONE, POST_NOTIFICATIONS, SYSTEM_ALERT_WINDOW.

- The `assets` source dir is wired to `packages/i18n/` (`uz.json`, `ru.json`, `en.json`), so
  one catalog serves Windows and Android.

### 3. Package release artifacts

`scripts/build-android.ps1` runs the Rust NDK build, Gradle release build, signs if needed,
checks the merged manifest with `aapt2`, copies the APK to `dist/`, and writes
`SHA256SUMS.txt`. The release APK is **not** in Play Store; publish it as a GitHub Release asset.

## Models (not in Git)

Model files are fetched at runtime with explicit user action from the pinned allowlist. For
local offline testing, download the three files from the pinned TinyASR commit/HF revision,
verify hashes from `crates/model-manager/src/manifest.rs`, and import them through the app UI
(Windows Settings → Language & models, Android Models tab → Offline import).

## Reproducibility notes

- `Cargo.lock` is committed; `rust-toolchain.toml` pins the stable channel, clippy/rustfmt and
  the `aarch64-linux-android` target.
- Gradle plugin versions are pinned in `apps/android/build.gradle.kts`; Compose BOM and AndroidX
  versions are pinned in `apps/android/app/build.gradle.kts`.
- The release build currently does not claim bit-for-bit reproducibility; record the toolchain
  versions used for each release in the release notes.
