# Privacy Policy / Maxfiylik siyosati

Sado **hech qanday ma'lumot yig'maydi, bulutga yubormaydi va sotmaydi**. Akkaunt, reklama,
analitika, crash reporter, telemetriya yoki avtomatik yangilanish yo'q.

## What leaves the device?

**Nothing**, except explicit model downloads that you start yourself:

- Download begins only after you click "Yuklab olish" / "Download" (or start an offline import
  from a file you pick).
- Requests use HTTPS to hosts allowlisted in `crates/model-manager/src/allowlist.rs`:
  `raw.githubusercontent.com`, `huggingface.co` and Hugging Face CDN hosts (pinned revisions).
- Each file is verified against the pinned SHA-256 in `manifest.rs` before use.
- No request includes identifiers, audio, transcripts, history, dictionary, snippets, or
  settings. No remote manifest or update check exists; no analytics/telemetry SDK is linked.
- Startup performs no network I/O. After models are installed, the app is fully offline.

## Data stored locally

| Data | Where | Default | User control |
| --- | --- | --- | --- |
| Settings | SQLite `settings` row (JSON) | — | Settings UI; delete app data/uninstall |
| Personal dictionary / snippets | SQLite tables | empty | Dictionary/Snippets tabs |
| History | SQLite `history` table | **OFF** | Toggle on/off; limit 1–5000; Clear; export JSON/share |
| Models | `models/` directory (`.gz` + extracted) | not installed | Download per model; Remove; offline import |
| Logs (Windows) | `%LOCALAPPDATA%\Sado\sado.log` | local only | Delete file/app data |
| Audio | RAM only during a dictation | not stored | Ends when recording/processing finishes |

Paths:
- Windows: `%LOCALAPPDATA%\Sado\models`, `%APPDATA%\Sado\sado.db`;
  uninstall/delete these folders to wipe all local data.
- Android: `filesDir/models`, `filesDir/sado.db`; "Clear storage" / uninstall wipes them.

History is disabled by default; when disabled no transcripts are saved. History is never synced.
Audio recordings are never written to disk; the live buffer is in memory and discarded.

## Clipboard behaviour

- Windows: `SendInput` is the primary insertion method. If you enable/choose the clipboard
  fallback, Sado writes the transcript to the clipboard, sends Ctrl+V, and restores the previous
  clipboard text (text-only) after a short delay.
- Android: tile/bubble and non-IME triggers copy the transcript to the clipboard and show a
  notification. The IME inserts text directly into the focused field without clipboard use.

## Permissions

- **Android**: `RECORD_AUDIO`, `INTERNET` (model downloads only), `FOREGROUND_SERVICE` +
  `FOREGROUND_SERVICE_MICROPHONE`, `POST_NOTIFICATIONS`, optional `SYSTEM_ALERT_WINDOW`.
  No SMS, contacts, call log, location, camera, storage, phone state, accessibility, boot,
  package query or install permissions.
- **Windows**: microphone via WASAPI; global hotkeys; `SendInput`/clipboard; optional startup
  entry in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` only when enabled; local files
  as listed above. No admin service, no driver, no firewall rule.

## Third-party and attribution

- TinyASR (Apache-2.0) runs locally; its Uzbek model was trained primarily on YODAS v3
  (ESPnet, CC BY 3.0) with the Uzbek model collaboration of kotib.ai.
- Silero VAD is MIT. Noto Sans font is SIL OFL 1.1.
- No third-party SDK sends data anywhere in Sado.

## Children, ads, accounts

- No ads, no purchases, no accounts, no user profiling, no interest-based content.
- The app does not knowingly collect personal information from anyone, including children.

## Changes

If this policy changes, the repository history and release notes will show it. The guiding
invariant remains: no telemetry, no cloud processing, network I/O only in
`crates/model-manager` after an explicit user action.
