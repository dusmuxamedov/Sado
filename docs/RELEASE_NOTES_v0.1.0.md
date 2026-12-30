# Sado v0.1.0 — Release Notes

Release date: 2026-12-30
Repository: https://github.com/dusmuxamedov/Sado
License: MIT (original code); TinyASR + models Apache-2.0; Silero VAD MIT; Noto Sans SIL OFL 1.1.

## Artifacts

| Artifact | Size (bytes) | SHA-256 |
| --- | --- | --- |
| `Sado-0.1.0-windows-x64.zip` (portable; contains `Sado.exe`) | 5,397,453 | `13cf6f23d435767604fb3fcf4713df4608ac583597b1bf69257828ea349d7a5f` |
| `Sado-0.1.0-android-arm64-v8a.apk` (signed) | 12,651,221 | `f5171e1d87e8b24af30bcbb7f0f8b1cf35738e3de434c14f38f7429f8c0ee86f` |

`SHA256SUMS.txt` contains both lines. Verify with `scripts/verify-sha256.ps1` (Windows) or
`scripts/verify-sha256.sh` (Linux/macOS). No MSI was produced for this build (WiX / cargo-wix not
installed in the build environment); the portable ZIP is the Windows release artifact. Windows
binaries are **unsigned** (SmartScreen may warn). The Android APK is **sideload-only** (no Play
Store) and signed with the release keystore kept outside the repository.

### Android signing certificate

- Signer DN: `CN=Abdulaziz Dusmuxamedov, OU=Sado, O=Sado, L=Tashkent, C=UZ`
- Certificate SHA-256 fingerprint:
  `8F:D0:E2:B9:7B:00:2D:7F:16:CB:8C:FD:66:EE:46:60:AA:C3:94:EF:C7:E2:B9:15:A9:46:1F:C3:F9:10:A0:33`
  (lowercase hex: `8fd0e2b97b002d7f16cb8cfd66ee4660aac394efc7e2b915a9461fc3f910a033`)

Verify with `apksigner verify --print-certs <apk>`.

### Merged APK permissions

`aapt2 dump permissions` on the built APK shows only:

- `android.permission.RECORD_AUDIO`
- `android.permission.INTERNET` (only `crates/model-manager`, user-clicked downloads)
- `android.permission.FOREGROUND_SERVICE`
- `android.permission.FOREGROUND_SERVICE_MICROPHONE`
- `android.permission.POST_NOTIFICATIONS`
- `android.permission.SYSTEM_ALERT_WINDOW` (opt-in bubble only)
- `uz.dusmuxamedov.sado.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION` (AndroidX app-internal
  signature-level self-permission; not a user-granted permission)

No SMS, contacts, call log, location, camera, media/storage, phone state, package-query,
install-packages, boot receiver, or accessibility permission/service.

## What's included

- Windows tray agent: global hotkeys (hold `Ctrl+Alt+Space`, toggle `Ctrl+Alt+Shift+Space`,
  cancel `Ctrl+Alt+X`, paste-last `Ctrl+Alt+V`; configurable), layered floating pill with live
  partial text + level bars, `SendInput` Unicode insertion with clipboard fallback, native Win32
  tray + WAV/WASAPI capture via `cpal`, UZ/RU/EN UI, on-demand egui Settings/History/Dictionary/
  Snippets/Models/Privacy window (separate process), opt-in launch-on-login, idle model unload.
- Android arm64-v8a app: Kotlin + Jetpack Compose UI (Home onboarding, Models, History,
  Dictionary, Snippets, Settings, Privacy/Trust), Voice Keyboard (`InputMethodService`),
  Quick Settings tile (`TileService` + transparent trampoline for Android 14+ FGS rules),
  opt-in floating bubble (`SYSTEM_ALERT_WINDOW`), foreground microphone service with ongoing
  notification, clipboard + notification results for tile/bubble, UZ/RU/EN UI.
- Shared Rust core: TinyASR Rust API (streaming `Session` + full-context `Transcription` pass),
  Silero VAD + TinyPAR helpers, Uzbek-only language packs (`uz-Latin-Russian` for Latin modes,
  `uz-Cyrl` for Cyrillic), text pipeline (2026 new Latin `Ö Ğ Ş Ç`, 1995 old Latin `oʻ gʻ sh ch`,
  Cyrillic; mixed Russian/English words in their own script inside `"..."`; voice commands,
  dictionary, snippets, optional filler removal), SQLite storage (history OFF by default),
  single network chokepoint `crates/model-manager` with pinned allowlist + SHA-256 verification
  and offline manual import, thin JNI bridge.
- Audit/trust docs: `README.md`, `llms.txt`, `AUDIT_GUIDE.md`, `SECURITY.md`,
  `docs/PRIVACY.md`, `docs/INSTALL_TRUST_GUIDE.md` (UZ/RU/EN), `docs/ARCHITECTURE.md`,
  `docs/BUILDING.md`, `NOTICE`, `THIRD_PARTY_NOTICES.md`, `LICENSE`, `deny.toml`.
- Local checks: `scripts/verify.ps1`, `scripts/check-network-boundary.py`,
  `scripts/verify-sha256.ps1/.sh`, `scripts/build-windows.ps1`, `scripts/build-android.ps1`,
  `scripts/generate-icons.ps1`. GitHub Actions are intentionally absent in v0.1.0.

## Model files (not committed; downloaded/imported by user action)

| File | Size | SHA-256 |
| --- | --- | --- |
| `uz.tzf.gz` | 34,192,850 B | `525696fb30a35ca5adb5615faec55553f451b9c2aa5401b33fa15bec2ae833b6` |
| `silero_vad.onnx.gz` | 1,936,861 B | `4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13` |
| `tinypar.tpar.gz` | 714,848 B | `e8b35212b43fd673de7fd86ced813fe44a2b126132a52b1c394d227e04917f4c` |

Pinned sources: TinyASR GitHub commit `c2e03f26442ab2e4b9e14c3919a85eede2f86d84` (Apache-2.0,
source vendored without models); Hugging Face `TelegramMessenger/TinyASR` revision
`0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239`.

## Verification performed (i3-1215U, 7.7 GB RAM, Windows 11 Pro)

- `cargo fmt --all -- --check` — passed.
- `cargo clippy --workspace --all-targets -- -D warnings` — passed (only the upstream TinyASR
  dependency emits a dead-code warning under `--cap-lints allow`).
- `cargo test --workspace` with a real model smoke test — all tests passed (model loaded
  0.41 s in release example / 2.8 s in debug test; `uz-Latn`, `uz-Latin-Russian`, `uz-Cyrl`
  present; 1 s silence final pass 75 ms, 0 words).
- `python scripts/check-network-boundary.py` — passed: only `crates/model-manager` has network
  code/deps; Android manifest permissions minimal; Kotlin has no network/WebView/dynamic code.
- Real `model-manager` download test (Silero VAD through GitHub pinned source) — SHA-256 verified
  and gzip extracted; cached second call performs no network I/O.
- Windows tray smoke test: idle Working Set 12.4–20.7 MB; model-loaded standalone process
  59.3 MB Working Set; egui settings process ~98 MB Working Set (separate, on-demand);
  tray warm start 54–65 ms via Python `subprocess`, first run after rebuild ~1.4–1.5 s
  (likely Windows Defender scan); idle CPU time 0.000 s over 6 s.
- Android APK: signed, `apksigner` cert SHA-256 matches the fingerprint above; `aapt2` merged
  permissions audited; native libs only `arm64-v8a` (`libsado_core.so`, plus AndroidX
  `libandroidx.graphics.path.so`); assets `uz.json`, `ru.json`, `en.json` present.
- Real Android device testing (microphone, IME enabling, tile/bubble, Android 14+ trampoline,
  Play Protect behaviour) has **not** been performed in this environment and must be done by
  the project owner on a physical arm64 device. Android performance numbers are not claimed.

## Known limitations

- Speech accuracy is not 100% (TinyASR upstream Uzbek: ~6.6% WER Common Voice 17, ~10.1% FLEURS).
- Android tile/bubble copies text to the clipboard instead of inserting directly (no
  AccessibilityService); the Voice Keyboard inserts directly. Android 14+ tile starts a
  transparent trampoline Activity for foreground-service permission.
- Windows `SendInput` cannot type into elevated/admin windows (UIPI); use clipboard mode.
- Windows release is unsigned; no MSI in v0.1.0; SmartScreen/Play Protect warnings are explained
  in `docs/INSTALL_TRUST_GUIDE.md` (never permanently disable protections).
- No GitHub Actions / CI attestations in v0.1.0 (owner decision); releases are built locally
  from public source and verified by SHA-256.
- `tinylid` and non-Uzbek language packs are intentionally not included.
