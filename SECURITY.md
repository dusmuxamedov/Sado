# Security Policy

## Scope

Sado is a local, offline-first dictation app. This policy covers the repository
`github.com/dusmuxamedov/Sado`, its Rust and Kotlin sources, its build/release scripts, and the
distributed release artifacts.

## Reporting a vulnerability

Please use GitHub's private vulnerability reporting ("Report a vulnerability" under the
repository's **Security** tab) and include:

- affected version/artifact and platform (Windows or Android),
- reproduction steps and impact,
- whether the issue requires a malicious local file, model, or network response,
- any suggested fix or patch.

Please do not open a public issue before a fix is available. This is a volunteer/open-source
project; reasonable coordinated disclosure is appreciated.

## Security design invariants

1. **Single network chokepoint** — only `crates/model-manager` may perform network I/O.
   HTTP client dependencies are allowed only in its `Cargo.toml`. `scripts/check-network-boundary.py`
   fails if network APIs, HTTP crates, or telemetry imports appear elsewhere.
2. **User-initiated downloads only** — startup never downloads anything. Model downloads only
   happen from an explicit click, use HTTPS, follow redirects manually against the host
   allowlist, validate file size, verify a pinned SHA-256, cap decompressed sizes, and write
   atomically.
3. **Allowlist + pinned sources** — URLs are built from constants in
   `crates/model-manager/src/allowlist.rs`:
   - `raw.githubusercontent.com` at TinyASR commit
     `c2e03f26442ab2e4b9e14c3919a85eede2f86d84`
   - `huggingface.co` / HF CDN hosts at revision
     `0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239`
   The manifest (sizes, SHA-256) is embedded in `crates/model-manager/src/manifest.rs`; no
   remote manifest is fetched.
4. **Minimal Android permissions** — see `apps/android/app/src/main/AndroidManifest.xml`.
   No SMS, contacts, call log, location, camera, storage, phone state, package query,
   install-packages, boot receiver, or AccessibilityService. Cleartext traffic is disabled;
   backup is disabled.
5. **No dynamic code / WebView** — no `WebView`, `DexClassLoader`, `PathClassLoader`, or
   reflection-based code loading; audited by the static script.
6. **No telemetry** — no analytics SDKs, crash reporters, accounts, ads, or auto-updaters.
7. **Local data only** — SQLite in the per-user/per-app data directory; history off by default;
   audio is never written to disk.
8. **License hygiene** — MIT for original code; TinyASR (source + models) Apache-2.0; Silero
   VAD MIT; Noto Sans SIL OFL 1.1. GPL/AGPL/LGPL dependencies are denied in `deny.toml`.
   TinyASR source is vendored at a pinned post-relicensing commit; the old crates.io
   `tinyasr 0.1.0` (GPL-3.0-or-later) is not used.
9. **No committed secrets** — `.env.example` is an empty template; `.gitignore` blocks
   keystores, certificates, databases, and model files. Signing material lives outside the
   repository (environment variables / GitHub secrets in the future).

## Threat model and residual risks

- **Model files are data, not code**, but they are parsed by the Rust engine. The pinned SHA-256
  check prevents tampered downloads; local manual imports are also hash-checked. TinyASR is a
  third-party Apache-2.0 dependency vendored for auditability.
- **Unsigned Windows binaries** — releases are currently unsigned; verify SHA-256 and source.
  SmartScreen will warn. Code signing (SignPath/EV) is a future step.
- **Android sideloading** — outside Play Store, Play Protect may warn for any APK. Verify the
  SHA-256 and the minimal permission list. Release keystore will be held by the owner outside
  the repository; losing it prevents update continuity. F-Droid/IzzyOnDroid readiness is
  intentional.
- **Android 14+ foreground-service rules** — tile/bubble uses a short transparent trampoline
  Activity so the microphone FGS starts while the app has a foreground component. This is a
  platform requirement, not a hidden background start.
- **Input injection** — Windows `SendInput` cannot type into elevated/admin windows (UIPI);
  the clipboard fallback is offered. Clipboard restore preserves text only where the previous
  clipboard contained text.
- **No CI/CD or build attestation** — GitHub Actions are intentionally not used in v0.1.0
  (owner's constraint). Releases are built locally from the public source, with
  `SHA256SUMS.txt`. This is weaker than source-built attestations and is stated honestly.
- **Reproducible builds** — dependency versions are locked in `Cargo.lock`; the Gradle wrapper
  and Android SDK/NDK versions are documented. Full bit-for-bit reproducibility is not yet
  claimed.
- **Speech accuracy** — not a security boundary; transcripts can contain errors.

## Supply chain

- `Cargo.lock` is committed; Rust dependencies are pinned in the lockfile.
- `deny.toml` restricts registries/git sources and allows only permissive licenses (MIT,
  Apache-2.0, BSD, ISC, Unicode-3.0, Zlib, BSL-1.0, CC0-1.0, MPL-2.0 for TLS roots if needed).
- `cargo-deny`/`cargo-audit` may be run locally on any machine with network access;
  GitHub Actions are disabled.
- Model weights are never committed; only the embedded checksums and source URLs are.

## Supported versions

Only the latest published release line (`0.1.x`) receives security fixes.
