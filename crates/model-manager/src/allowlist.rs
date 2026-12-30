//! The single network chokepoint of Sado.
//!
//! Every URL the application is ever allowed to contact is built from the
//! constants in this file. Downloads happen only when the user explicitly
//! requests a language pack or helper model, and every file is verified
//! against its pinned SHA-256 before it is extracted or loaded.
//!
//! Audit map:
//! - `GITHUB_COMMIT` pins the exact upstream source commit.
//! - `HF_REVISION` pins the exact Hugging Face repository revision.
//! - `ALLOWED_HOSTS` is the complete host allowlist. Redirects are followed
//!   manually and checked hop by hop against this list.
//! - No remote manifest is fetched; the manifest lives in `manifest.rs`.

/// Pinned TinyASR commit (includes the Apache-2.0 relicensing commit
/// `ded454fb883c967cbb970a866170ada4b7f85fc9` from 2026-12-29).
pub const GITHUB_COMMIT: &str = "c2e03f26442ab2e4b9e14c3919a85eede2f86d84";

/// Pinned Hugging Face revision for `TelegramMessenger/TinyASR`.
pub const HF_REVISION: &str = "0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239";

/// Immutable raw GitHub base URL at [`GITHUB_COMMIT`].
pub const GITHUB_MODELS_BASE: &str = "https://raw.githubusercontent.com/dkaraush/tinyasr/c2e03f26442ab2e4b9e14c3919a85eede2f86d84/models/";

/// Immutable Hugging Face base URL at [`HF_REVISION`].
pub const HF_MODELS_BASE: &str = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models/";

/// Complete host allowlist. Exact match, lowercase.
///
/// `raw.githubusercontent.com` is the primary source. `huggingface.co` and
/// the Hugging Face LFS bridge hosts are the secondary source (Hugging Face
/// redirects large files to its CDN). No other host may ever be contacted.
pub const ALLOWED_HOSTS: &[&str] = &[
    "raw.githubusercontent.com",
    "huggingface.co",
    "cas-bridge.xethub.hf.co",
    "cdn-lfs.hf.co",
    "cdn-lfs-us-1.hf.co",
    "cdn-lfs-eu-1.hf.co",
    "us.aws.cdn.hf.co",
    "eu.aws.cdn.hf.co",
    "ap.aws.cdn.hf.co",
];

/// Hosts that may serve a model download. Only HTTPS is accepted.
pub fn host_allowed(host: &str) -> bool {
    let h = host.to_ascii_lowercase();
    ALLOWED_HOSTS.iter().any(|allowed| *allowed == h)
}

/// Returns the GitHub raw URL for an allowlisted model filename.
pub fn github_url(filename: &str) -> String {
    format!("{GITHUB_MODELS_BASE}{filename}")
}

/// Returns the Hugging Face URL for an allowlisted model filename.
pub fn huggingface_url(filename: &str) -> String {
    format!("{HF_MODELS_BASE}{filename}")
}
