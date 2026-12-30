# Third-Party Notices

Sado is licensed under the MIT License (see `LICENSE`). This file lists the
third-party components and data used by the project. It is maintained by hand
and by the release audit checklist in `AUDIT_GUIDE.md`.

## Vendored source

| Component | Version / pin | License | Location |
| --- | --- | --- | --- |
| TinyASR | git commit `c2e03f26442ab2e4b9e14c3919a85eede2f86d84` (2026-12-29) | Apache-2.0 | `third_party/tinyasr/` (source only; upstream `LICENSE` retained) |

Upstream license change: commit `ded454fb883c967cbb970a866170ada4b7f85fc9`
("License update from GPL-v3 to Apache 2.0", 2026-12-29). The crates.io package
`tinyasr 0.1.0` (published 2026-12-16) still declares GPL-3.0-or-later and is
deliberately not used.

## Model files (downloaded with explicit user action, never committed)

| File | Source | Size (bytes) | SHA-256 | License / attribution |
| --- | --- | --- | --- | --- |
| `uz.tzf.gz` | TinyASR `models/` at pinned commit; Hugging Face `TelegramMessenger/TinyASR` revision `0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239` | 34,192,850 | `525696fb30a35ca5adb5615faec55553f451b9c2aa5401b33fa15bec2ae833b6` | Apache-2.0; trained with YODAS v3 (CC BY 3.0); Uzbek model collaboration with kotib.ai |
| `silero_vad.onnx.gz` | TinyASR `models/` at pinned commit | 1,936,861 | `4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13` | Silero VAD — MIT |
| `tinypar.tpar.gz` | TinyASR `models/` at pinned commit | 714,848 | `e8b35212b43fd673de7fd86ced813fe44a2b126132a52b1c394d227e04917f4c` | Apache-2.0 (part of TinyASR) |

TinyASR README attribution: models were trained primarily on YODAS v3
(ESPnet, CC BY 3.0), a corpus of Creative Commons-licensed YouTube audio; see
the dataset card for per-source attribution.

## Fonts and assets

| Component | License | Notes |
| --- | --- | --- |
| Noto Sans Regular (`assets/fonts/NotoSans-Regular.ttf`, license `assets/fonts/OFL.txt`) | SIL Open Font License 1.1 | Used by the Windows settings UI; Android uses system fonts |
| Sado logo and icons (`assets/logo/`, `apps/windows/assets/sado.ico`, Android mipmaps) | MIT | Original artwork created for this project (`scripts/generate-icons.ps1`) |

## Direct Rust / Android dependencies

| Component | License | Usage |
| --- | --- | --- |
| TinyASR (vendored) | Apache-2.0 | Speech recognition engine |
| ureq + rustls + ring + webpki-roots + url | MIT / Apache-2.0 / ISC / OpenSSL / MPL-2.0 | HTTPS model downloads (only in `model-manager`) |
| sha2, flate2, hex, thiserror | MIT / Apache-2.0 | Hashing, gzip, errors |
| rusqlite (bundled SQLite) | MIT / Public Domain (SQLite) | Local storage |
| serde / serde_json | MIT / Apache-2.0 | Settings/JSON APIs |
| cpal | Apache-2.0 | Windows microphone capture |
| arboard | MIT / Apache-2.0 | Windows clipboard fallback |
| eframe / egui | MIT / Apache-2.0 | On-demand Windows settings UI |
| rfd | MIT | File dialogs |
| windows-sys 0.52, winres | MIT / Apache-2.0 | Win32 bindings and icon resource |
| jni | MIT / Apache-2.0 | Thin Android JNI bridge |
| AndroidX Compose / Activity Compose / Kotlin / Coroutines | Apache-2.0 | Android UI and shell |

The exact transitive inventory is available locally with `cargo metadata` / `cargo deny` and in
the release `SBOM` note. GPL, AGPL and LGPL dependencies are denied in `deny.toml`. Model
weights are never committed; only SHA-256 values and pinned source URLs are embedded.
