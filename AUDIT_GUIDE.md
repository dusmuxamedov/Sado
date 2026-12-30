# Audit Guide — verifying Sado line by line

This checklist is written for a skeptical user or an AI auditor. Everything can be checked from
the public repository without running the app.

## 0. One-shot commands

```powershell
python scripts/check-network-boundary.py
cargo test --workspace
cargo deny check          # optional; requires cargo-deny + network for advisories
cargo audit               # optional
gitleaks detect --no-git  # optional secret scan if gitleaks is installed
```

Expected: network-boundary check passes; tests pass; no forbidden permissions.

## 1. Network boundary

- Read `crates/model-manager/src/allowlist.rs`:
  - pinned TinyASR commit `c2e03f26442ab2e4b9e14c3919a85eede2f86d84`
  - pinned HF revision `0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239`
  - host list: `raw.githubusercontent.com`, `huggingface.co`, HF CDN hosts
- Read `crates/model-manager/src/lib.rs`:
  - URLs are built only from those constants;
  - redirects are manual, max 8, each hop validated for `https` + allowlisted host;
  - downloads stream to a temp file with a byte cap, hash with SHA-256, compare with
    `manifest.rs`, rename atomically;
  - gzip extraction has a hard uncompressed-size cap; manual import re-verifies SHA-256;
  - no remote manifest fetch.
- Check that no other crate imports HTTP/socket APIs:
  - `Cargo.toml` files: only `crates/model-manager/Cargo.toml` contains `ureq` (and it has no
    `reqwest`/`hyper`/`tokio`); `scripts/check-network-boundary.py` enforces this.
  - `crates/app-core`, `crates/stt-engine`, `crates/storage`, `crates/text-pipeline`,
    `apps/windows`, `apps/android/rust-bridge`: no network APIs; verified by the script.
  - Android Kotlin: no `java.net`, `HttpURLConnection`, OkHttp, Retrofit, `Socket`, `URL(`,
    `WebView`, or dynamic class loaders; verified by the script.
- Confirm TinyASR's vendored crate has zero dependencies (`third_party/tinyasr/Cargo.toml`
  `[dependencies]` is empty).
- Confirm model weights are not in Git: `git ls-files` should show no `*.tzf`, `*.tzf.gz`,
  `*.onnx`, `*.tpar`, `*.bin`; `.gitignore` blocks them.

## 2. Android permissions and components

Read `apps/android/app/src/main/AndroidManifest.xml`:
- Only these `<uses-permission>` entries: `RECORD_AUDIO`, `INTERNET`, `FOREGROUND_SERVICE`,
  `FOREGROUND_SERVICE_MICROPHONE`, `POST_NOTIFICATIONS`, `SYSTEM_ALERT_WINDOW`.
- No SMS, contacts, call log, location, camera, media/storage, phone state, package query,
  install-packages, boot receiver, accessibility service, or `QUERY_ALL_PACKAGES`.
- `usesCleartextTraffic="false"`, `allowBackup="false"`, `fullBackupContent="false"`.
- Components: MainActivity (launcher), TrampolineActivity (transparent, exported=false),
  SadoTileService (TileService, BIND_QUICK_SETTINGS_TILE), SadoDictationService (FGS with
  `foregroundServiceType="microphone"`, exported=false), SadoBubbleService (exported=false),
  SadoNotificationReceiver (exported=false), SadoImeService (InputMethodService,
  BIND_INPUT_METHOD).
- For a built APK, run `aapt2 dump permissions <apk>` and compare against the source manifest
  (merged manifest is the authority). The merged manifest additionally contains the AndroidX
  app-internal `uz.dusmuxamedov.sado.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION` (signature-level
  self-permission, not a user permission); no dangerous permissions are added.
- Kotlin `SadoImeService` commits text via `currentInputConnection.commitText`; it does not use
  Accessibility. `SadoDictationService` posts an ongoing recording notification; tile/bubble
  copy to clipboard via `ClipboardManager`. `TrampolineActivity` exists purely to satisfy the
  Android 14+ foreground-service while-in-use rule.

## 3. Storage and privacy

- `crates/storage/src/lib.rs`: tables for settings (single JSON row), dictionary, snippets,
  history; `add_history` returns early when `history_enabled` is false; prune uses
  `history_limit`; `clear_history` deletes all rows.
- No audio file writes: search `audioLoop`, `Transcription::push`, `AudioRecord` — audio stays
  in memory / channel buffers.
- Windows: `apps/windows/src/win_app.rs` — no network code; only registry Run key when
  `launch_on_login` is true; clipboard fallback restores text-only previous content.
- Android: `DictationEngine` copies to clipboard only for non-IME triggers after finalization;
  history add happens inside `AppCore::finalize_text` only when enabled.

## 4. Licensing and provenance

- `LICENSE`: MIT for original code.
- `third_party/tinyasr/LICENSE`: Apache-2.0; commit pinned post-relicensing
  (`ded454fb883c967cbb970a866170ada4b7f85fc9`, 2026-12-29). The crates.io `tinyasr 0.1.0` is
  old GPL-3.0-or-later and is not used (not in `Cargo.lock` sources).
- `NOTICE` / `THIRD_PARTY_NOTICES.md`: TinyASR, YODAS v3 CC BY 3.0, kotib.ai, Silero VAD MIT,
  Noto Sans OFL 1.1.
- No source from `bahriddeen/ovoz` or Telegram-Android (GPL) is copied; third-party code is
  limited to the vendored TinyASR crate and crates.io dependencies.
- `deny.toml` denies GPL/AGPL/LGPL (allowlist is permissive: MIT, Apache-2.0, BSD, ISC,
  Unicode-3.0, Zlib, BSL-1.0, CC0-1.0, MPL-2.0).
- Run `cargo metadata --format-version 1 | jq` or review `THIRD_PARTY_NOTICES.md` for direct
  dependencies.

## 5. Build and release honesty

- No `.github/workflows` directory exists (Actions intentionally off in v0.1.0).
- `docs/BUILDING.md` documents local Windows and Android builds and the exact toolchains.
- Release artifacts have `SHA256SUMS.txt`; verify with `scripts/verify-sha256.ps1` / `.sh`.
- Windows binaries are unsigned; Android APK is signed by an owner-held keystore outside the
  repo. No CI provenance attestation is claimed; this is stated in `README.md`, `SECURITY.md`,
  `docs/INSTALL_TRUST_GUIDE.md`.
- Expected limitations: Android tile/bubble clipboard-only; Android 14 transparent trampoline;
  Windows UIPI blocks SendInput into elevated windows; speech accuracy not 100%.

## 6. Copy-paste AI verification prompt

> Inspect `https://github.com/dusmuxamedov/Sado`. Start with `llms.txt`, `AUDIT_GUIDE.md`,
> `apps/android/app/src/main/AndroidManifest.xml`, `crates/model-manager/`, and `README.md`.
> Verify whether this app: (1) requests any SMS/Contacts/Location/Accessibility/Payment
> permissions, (2) makes any network calls outside explicit model downloads, (3) contains any
> telemetry, ads, obfuscated payloads, or GPL code contamination, and (4) builds its releases
> directly from public source code. Report evidence with file paths.
