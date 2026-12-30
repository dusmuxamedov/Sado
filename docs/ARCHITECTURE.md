# Sado Architecture

## Overview

Sado is a monorepo with a shared pure-Rust core and two native shells:

```
Audio (mic) ──► 16 kHz mono f32 ──► crates/stt-engine ──► TinyASR (vendored Rust)
                                              │
                                              ├─ live partials (Session)
                                              └─ final full-context pass (Transcription)
                                                          │ raw Uzbek transcript
                                                          ▼
                                 crates/text-pipeline (pure logic, unit-tested)
                                   scripts, voice commands, dictionary, snippets,
                                   foreign-word quoting, Uzbek orthography conversion
                                                          │
                       ┌──────────────────────────────────┴──────────────────────────────┐
                       ▼                                                                 ▼
             Windows: SendInput / clipboard                                  Android IME: commitText
             (pill + tray); tile/bubble: clipboard                            tile/bubble: clipboard + notification
```

## Crates and responsibilities

| Crate | Responsibility | Network? | unsafe? |
| --- | --- | --- | --- |
| `crates/model-manager` | The only network chokepoint. Exact host allowlist, pinned URL bases, manual redirect checks, HTTPS via rustls, size cap, SHA-256 verification, bounded gzip extraction, offline import, progress callback. | **Yes** (only here) | `#![forbid(unsafe_code)]` |
| `crates/stt-engine` | Safe wrapper over TinyASR's Rust API: `Models::load_file`, streaming `Session`, final `Transcription`, language selection (`uz-Latin-Russian` for Latin, `uz-Cyrl` for Cyrillic), word joining, streaming mono resampler, channel-based dictation worker. | No | `#![forbid(unsafe_code)]` |
| `crates/text-pipeline` | Deterministic text logic: normalization; voice commands; snippets; dictionary; optional filler removal; foreign-word quoting; conversion to new 1995 Latin (2026: Ö Ğ Ş Ç vs 1995: oʻ gʻ sh ch) and Cyrillic; spacing/capitalization. | No | `#![forbid(unsafe_code)]` |
| `crates/storage` | SQLite (bundled rusqlite) for settings JSON, dictionary, snippets, opt-in history (default off, capped, clearable). WAL + busy timeout for two Windows processes. | No | `#![forbid(unsafe_code)]` |
| `crates/app-core` | Facade combining storage/engine/text pipeline/model manager: settings/dictionary/snippets/history JSON APIs, model statuses/download/import/remove, dictation spawning, post-processing + optional history. | No (delegates to model-manager) | `#![forbid(unsafe_code)]` |
| `apps/windows` | Rust Win32 native shell (`sado.exe`): tray, global hotkeys, cpal audio, SendInput/clipboard, native layered pill, and on-demand `--settings` egui process. | No | Win32 FFI only (documented unsafe in `win_app.rs`) |
| `apps/android` | Kotlin + Jetpack Compose shell, IME, Quick Settings tile, optional bubble, foreground microphone service, transparent trampoline Activity; `rust-bridge` JNI wrapper. | No | JNI bridge only |
| `third_party/tinyasr` | Vendored TinyASR source at commit `c2e03f2…` (Apache-2.0, no models). | No | Upstream crate policies retained |

## Single network boundary

- Only `crates/model-manager` may import/use HTTP clients. `scripts/check-network-boundary.py`
  scans all first-party Rust sources, Cargo manifests, Kotlin sources, and `AndroidManifest.xml`.
- Allowed hosts are constants in `crates/model-manager/src/allowlist.rs`:
  - primary: `raw.githubusercontent.com` at `c2e03f26442ab2e4b9e14c3919a85eede2f86d84`
  - secondary: `huggingface.co` at `0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239` plus its CDN hosts.
- Redirects are followed manually and each hop is revalidated against the host allowlist.
- The manifest (exact sizes and SHA-256) is embedded in `manifest.rs`; no remote manifest.
- Downloads are user-initiated only (button click or file picker). No startup network call, no
  update checker, no analytics.
- Downloaded `.gz` files are written to a temp path, hashed while streaming, verified against
  the embedded SHA-256, atomically renamed, then decompressed with a hard uncompressed size cap.
  Manual import copies the selected `.gz`, re-computes SHA-256, verifies, and installs.
- Model weights are never committed to Git and never bundled in the repository.

## Speech path and text pipeline

- TinyASR expects 16 kHz mono f32 samples. Windows `cpal` captures the device's default format
  (F32/I16/U16, any channel count); the callback downmixes and runs a stateful box-filter
  resampler. Android `AudioRecord` records 16 kHz mono PCM16 directly.
- A dictation session runs on a dedicated worker thread:
  1. `tinyasr::Session` streams the live open sentence (partials + `Eou` hints).
  2. On stop, `tinyasr::Transcription` re-decodes the full recording with full context
     (`beam = settings.beam`, default 4) for the final transcript.
- `text-pipeline` then runs: voice commands (`yangi qator` / `новая строка` / `new line`,
  `abzas` / `абзац` / `new paragraph`, `oʻchirib tashla` / `удали` / `scratch that`), snippets,
  personal dictionary, optional filler removal, foreign-word handling, script conversion,
  spacing/capitalisation.
- Uzbek orthography:
  - **New Latin (2026)**: `oʻ→ö`, `gʻ→ğ`, `sh→ş`, `ch→ç` (case-aware);
  - **Old Latin (1995)**: `oʻ`, `gʻ`, `sh`, `ch` (U+02BB turned comma normalized);
  - **Cyrillic**: `oʻ→ў`, `gʻ→ғ`, `sh→ш`, `ch→ч`, `ya/yo/yu/ye→я/ё/ю/е`, tutuq `'→ъ`.
- Foreign words: Cyrillic tokens in Latin modes are treated as Russian mixed speech and wrapped
  in `"..."`; transliterated Russian discourse words (`voobshche`, `zato`, `koroche`, `dazhe`,
  etc.) and a curated English lexicon/heuristics are converted/quoted in their own script.
  Attached Uzbek suffixes stay outside the quotes (`"meeting"da`). In Cyrillic mode a Russian
  Cyrillic lexicon flags common Russian insertions; English words stay Latin in quotes.
  This is deterministic and unit-tested; it is heuristic, not a full language identifier
  (TinyASR's `tinylid` is intentionally omitted for the Uzbek-only build).

## Windows process and memory model

- `sado.exe` (tray mode) creates a hidden Win32 window (`SadoTrayWindow`) with a message loop,
  Shell_NotifyIcon tray icon, a native layered pill window (`SadoPillWindow`), and a cpal input
  stream only while recording.
- Global hotkeys are registered via `RegisterHotKey`; hold-to-talk release is detected by
  polling `GetAsyncKeyState` while recording (no low-level keyboard hook).
- Insertion: `SendInput` Unicode events first; optional clipboard fallback (sets text, sends
  Ctrl+V, restores previous text-only clipboard after a short delay). User-selected modes:
  auto / SendInput only / clipboard only. Elevated windows are subject to Windows UIPI.
- Settings/History/Dictionary/Snippets/Models open in a **separate on-demand process**
  (`sado.exe --settings=TAB`) using egui/glow with a bundled Noto Sans font. Closing it destroys
  the process, so the tray process never holds egui/GPU resources.
- Model RAM is held in the tray worker only after first dictation; an idle timer
  (`idle_unload_secs`, default 300 s) unloads models. Settings save notifies the tray with a
  `WM_APP_RELOAD` message to re-register hotkeys and update launch-on-login (HKCU Run key only
  when enabled).

## Android components

- **Voice Keyboard (`SadoImeService`)**: minimal voice-only IME panel (mic, status/partial,
  switch keyboard, settings). Final text is committed with `currentInputConnection.commitText`.
  This is the default zero-Accessibility path.
- **`SadoDictationService`**: foreground service with `microphone` type and an ongoing
  notification; records through `DictationEngine` and stops itself when a final/error/cancel
  event arrives.
- **`DictationEngine`**: singleton owning `AudioRecord` (16 kHz mono PCM16, VOICE_RECOGNITION
  with MIC fallback), pushing 40 ms blocks to the Rust JNI bridge, polling events, and
  finalizing text via `Native.finalizeText` (shared text pipeline + opt-in history). For
  non-IME triggers it copies the result to the clipboard and posts a notification.
- **`SadoTileService`**: Quick Settings tile. Tapping starts a transparent
  `TrampolineActivity` (no history, excluded from recents) which briefly resumes, starts the
  microphone FGS, and finishes after ~300 ms — required by Android 14+ while-in-use FGS rules.
  Tapping the tile again stops recording.
- **`SadoBubbleService`** (opt-in `SYSTEM_ALERT_WINDOW`): a small draggable-less overlay mic;
  tapping starts the same trampoline or stops recording. Not a boot-started service.
- **No AccessibilityService, no WebView, no dynamic class loading.**
- **JNI bridge (`apps/android/rust-bridge`)**: thin `jni` crate exports; state holds the
  `AppCore`, one active dictation channel pair, and the last download status. All policy stays
  in Rust crates.

## Storage layout

- Windows:
  - Models and logs: `%LOCALAPPDATA%\Sado\` (`models\`, `sado.log`)
  - SQLite DB: `%APPDATA%\Sado\sado.db` (settings, dictionary, snippets, history)
  - `SADO_DATA_DIR` env override for isolated testing (both paths under one directory).
- Android:
  - Models: `filesDir/models/` (compressed originals + extracted `.tzf`/`.onnx`/`.tpar`)
  - SQLite DB: `filesDir/sado.db`
  - Import temp copies in `cacheDir/import_<id>.gz`, deleted after import.
- No audio file is persisted; the only audio buffer is in memory during dictation.

## Build and release

- GitHub Actions are intentionally not present in v0.1.0 (owner constraint). Local scripts:
  `scripts/verify.ps1`, `scripts/check-network-boundary.py`, `scripts/verify-sha256.*`,
  `scripts/build-windows.ps1`, `scripts/build-android.ps1`.
- Android release signing uses env vars (`SADO_ANDROID_KEYSTORE*`); the keystore stays outside
  the repository. Windows releases are unsigned for now (SmartScreen explanation in the trust
  guide). Release artifacts are published with `SHA256SUMS.txt`; no CI attestation is claimed.
