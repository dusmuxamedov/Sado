# Sado — Offline Voice Keyboard and Dictation for Windows and Android

[Oʻzbek](README.md) · [Русский](README-RU.md) · [English](README-EN.md)

**Sado is an Uzbek speech-to-text app that works 100% offline, has zero telemetry, and is open source.**

- Windows 10/11 **x64**: a lightweight tray app.
- Android 8.0+ **arm64-v8a**: a voice keyboard and sideloadable APK.
- Release: <https://github.com/dusmuxamedov/Sado/releases/tag/v0.1.0>
- Source code: <https://github.com/dusmuxamedov/Sado>

After the first model download, no internet connection is required: speech is processed only on your device.

---

## Features

- Uzbek speech-to-text.
- Three writing systems:
  - new 2026 Latin alphabet: `Ö Ğ Ş Ç`;
  - old 1995 Latin alphabet: `oʻ gʻ sh ch`;
  - Cyrillic.
- Mixed Russian/English words inside Uzbek speech are emitted in their own script inside quotes: `"вообще"`, `"короче"`, `"deadline"`.
- Personal dictionary, snippets, and voice commands such as `new line`, `new paragraph`, `scratch that`.
- Windows: global hotkeys, tray menu, floating pill, automatic text injection.
- Android: **Sado Voice Keyboard (IME)**, Quick Settings tile, and optional floating bubble.

UI languages: Uzbek (default), Russian, and English.

---

## Security and privacy

- **No telemetry**, analytics, ads, tracking IDs, accounts, or cloud sync.
- **Audio is never saved to disk**; it is processed in memory during dictation.
- **History is off by default** and is stored locally in SQLite only if you enable it.
- **Network access is used only for model downloads** started by an explicit click, or for offline `.gz` import.
- Every model file is verified with SHA-256.
- Android permissions are minimal: microphone, notifications, foreground service, and optional overlay. There are no SMS, contacts, location, camera, call-log, or AccessibilityService permissions.
- Android text insertion uses the standard IME API, not AccessibilityService.
- Sado code is MIT; TinyASR is Apache-2.0; Silero VAD is MIT; Noto Sans is SIL OFL 1.1. See `LICENSE`, `NOTICE`, and `llms.txt`.

The Windows binary is currently unsigned, so SmartScreen may warn. The APK is not on Google Play, so Play Protect may warn about an unknown developer. This is normal for unsigned/sideloaded software; download only from the official release and verify SHA-256.

### Ask an AI to audit it

You can give this prompt to any AI code auditor:

```text
Inspect https://github.com/dusmuxamedov/Sado. Start with README-EN.md, llms.txt,
apps/android/app/src/main/AndroidManifest.xml,
crates/model-manager/src/allowlist.rs, and
scripts/check-network-boundary.py.

Verify with file-path evidence:
1) no SMS, contacts, call log, location, camera, storage, phone-state or
   AccessibilityService permissions;
2) network calls exist only in crates/model-manager and only for explicit
   model downloads;
3) no telemetry, ads, tracking, WebView, DexClassLoader or dynamic code loading;
4) dependencies and licenses are compatible with MIT/Apache-2.0 distribution;
5) release artifact names and SHA-256 hashes match the release notes.
Report any mismatch.
```

---

## Download

Official release: <https://github.com/dusmuxamedov/Sado/releases/tag/v0.1.0>

| Device | File | Size |
| --- | --- | ---: |
| Windows 10/11 **64-bit PC** | `Sado-0.1.0-Windows-PC-x64.zip` | 5.15 MB |
| Android 8.0+ **arm64-v8a phone** | `Sado-0.1.0-Android-Phone-arm64.apk` | 12.1 MB |
| One-click Windows hash checker | `Sado-0.1.0-Hash-Checker-Windows.cmd` | 1.4 KB |
| Manual checksum list | `Sado-0.1.0-SHA256SUMS.txt` | 199 B |

The APK supports only **arm64-v8a**. Most Android phones released after 2019 are arm64; very old 32-bit devices may not install it.

---

## Verify SHA-256

### Easiest method on Windows

1. Download these files into the same folder, for example `Downloads`:
   - `Sado-0.1.0-Windows-PC-x64.zip`
   - `Sado-0.1.0-Android-Phone-arm64.apk` (if you also need Android)
   - `Sado-0.1.0-Hash-Checker-Windows.cmd`
2. Double-click `Sado-0.1.0-Hash-Checker-Windows.cmd`.
3. Success looks like:

```text
OK: Sado-0.1.0-Android-Phone-arm64.apk
OK: Sado-0.1.0-Windows-PC-x64.zip
HAMMASI TOGRI / ALL FILES VERIFIED.
```

If it prints `XATO / MISMATCH`, delete the file and download it again.

### PowerShell

```powershell
cd $env:USERPROFILE\Downloads
Get-FileHash .\Sado-0.1.0-Windows-PC-x64.zip -Algorithm SHA256
Get-FileHash .\Sado-0.1.0-Android-Phone-arm64.apk -Algorithm SHA256
```

Expected hashes (case does not matter):

```text
13cf6f23d435767604fb3fcf4713df4608ac583597b1bf69257828ea349d7a5f  Sado-0.1.0-Windows-PC-x64.zip
f5171e1d87e8b24af30bcbb7f0f8b1cf35738e3de434c14f38f7429f8c0ee86f  Sado-0.1.0-Android-Phone-arm64.apk
```

### Git Bash

```bash
cd ~/Downloads
sha256sum Sado-0.1.0-Windows-PC-x64.zip Sado-0.1.0-Android-Phone-arm64.apk
```

### macOS Terminal

```bash
cd ~/Downloads
shasum -a 256 Sado-0.1.0-Windows-PC-x64.zip Sado-0.1.0-Android-Phone-arm64.apk
```

### How to read the result

- Matching hash means the file is identical to the official release artifact.
- `No such file or directory` / `Cannot find path` means the terminal is in the wrong folder or the filename differs.
- A different hash means the file is incomplete or tampered with; do not run it, delete it, and download again.

---

## Install and use on Windows

1. Extract `Sado-0.1.0-Windows-PC-x64.zip`.
2. Run `Sado.exe`.
3. If SmartScreen appears, verify the hash first, then choose **More info → Run anyway**.
4. Right-click the Sado tray icon → **Settings**.
5. In **Models**, download `uz`, `vad`, and `tinypar` (about 37 MB on first download).
6. Default hotkeys:
   - `Ctrl + Alt + Space` — hold to dictate;
   - `Ctrl + Alt + Shift + Space` — start/stop;
   - `Ctrl + Alt + X` — cancel;
   - `Ctrl + Alt + V` — paste the last transcript.

If a text field has focus, text is sent there. If no text field is focused, the Windows build does not currently detect that and switch to clipboard automatically; use clipboard insertion mode or `Ctrl+Alt+V`.

---

## Install and use on Android

1. Download the APK on the phone or transfer it from a computer.
2. Allow unknown-app installation only for the browser/file manager you used.
3. Let Play Protect scan the APK.
4. Open Sado:
   - download the model;
   - allow microphone access;
   - enable **Sado Voice Keyboard** in the keyboard settings.
5. In any app, tap a text field, switch the keyboard to **Sado Voice Keyboard**, and tap the microphone.

Text from the Quick Settings tile or floating bubble is copied to the clipboard with a notification. This is intentional so the app does not need AccessibilityService.

---

## Architecture

- `crates/stt-engine` — TinyASR wrapper, resampling, streaming/final transcription.
- `crates/text-pipeline` — Uzbek alphabets, foreign-word quoting, commands, dictionary, snippets.
- `crates/storage` — local SQLite.
- `crates/model-manager` — the only networking module: allowlist, HTTPS, SHA-256, offline import.
- `crates/app-core` — shared logic for Windows and Android.
- `apps/windows` — Rust + Win32 tray, cpal audio, egui settings.
- `apps/android` — Kotlin + Jetpack Compose, IME, TileService, foreground service; Rust core through JNI.
- `third_party/tinyasr` — pinned TinyASR source; model weights are not stored in Git.

Run the network-boundary audit:

```bash
python scripts/check-network-boundary.py
```

## Known limitations in v0.1.0

This is the first public release. Automated Rust tests, a real-model smoke test, hash checks, and permission audits pass; real-device Android and live-microphone validation are ongoing. Recognition is not guaranteed to be perfect in noise. The Windows binary is unsigned. Only the Uzbek model pack is configured; other TinyASR languages require additional model packs.

Sado original code is MIT. TinyASR is Apache-2.0, Silero VAD is MIT, Noto Sans is SIL OFL 1.1. See `LICENSE`, `NOTICE`, and `llms.txt`.
