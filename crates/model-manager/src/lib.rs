#![forbid(unsafe_code)]
//! Model download, verification and local import.
//!
//! This is the **only** Rust crate in Sado permitted to perform network I/O.
//! The CI/local audit script `scripts/check-network-boundary.py` enforces
//! that invariant. Every download is user-initiated, HTTPS-only, restricted
//! to the exact hosts in [`allowlist::ALLOWED_HOSTS`], and verified against
//! the SHA-256 values in [`manifest::SPECS`] before use.

pub mod allowlist;
pub mod manifest;

use flate2::read::GzDecoder;
pub use manifest::ModelSpec;
use manifest::SPECS;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;
use thiserror::Error;
use url::Url;

/// Progress snapshot passed to a caller-provided callback.
#[derive(Debug, Clone)]
pub struct Progress {
    pub model_id: &'static str,
    pub source: &'static str,
    pub downloaded: u64,
    pub total: u64,
}

/// Errors returned by this crate.
#[derive(Debug, Error)]
pub enum ModelError {
    #[error("unknown model id: {0}")]
    UnknownModel(String),
    #[error("host is not in the allowlist: {0}")]
    HostNotAllowed(String),
    #[error("invalid URL: {0}")]
    InvalidUrl(String),
    #[error("too many redirects while downloading")]
    TooManyRedirects,
    #[error("HTTP error: {0}")]
    Http(String),
    #[error("network or file I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("SHA-256 mismatch for {file}: expected {expected}, got {actual}")]
    HashMismatch {
        file: String,
        expected: String,
        actual: String,
    },
    #[error("size mismatch for {file}: expected {expected} bytes, got {actual} bytes")]
    SizeMismatch {
        file: String,
        expected: u64,
        actual: u64,
    },
    #[error("file is larger than the allowed limit ({0} bytes)")]
    TooLarge(u64),
    #[error("gzip decompression failed: {0}")]
    Gzip(String),
    #[error("model file is not installed: {0}")]
    NotInstalled(String),
}

/// Returns true when the decompressed file for `id` exists and is non-empty.
pub fn is_installed(dir: &Path, id: &str) -> bool {
    let Some(s) = manifest::spec(id) else {
        return false;
    };
    fs::metadata(manifest::extracted_path(dir, s))
        .map(|m| m.is_file() && m.len() > 0)
        .unwrap_or(false)
}

/// Returns the decompressed path if the model is installed.
pub fn installed_path(dir: &Path, id: &str) -> Option<PathBuf> {
    if is_installed(dir, id) {
        manifest::spec(id).map(|s| manifest::extracted_path(dir, s))
    } else {
        None
    }
}

/// Computes the lowercase hex SHA-256 of a file.
pub fn sha256_file(path: &Path) -> Result<String, ModelError> {
    let mut file = File::open(path)?;
    let mut hash = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
    }
    Ok(hex::encode(hash.finalize()))
}

/// Verifies a file's SHA-256 against the pinned value.
pub fn verify_sha256(path: &Path, expected: &str) -> Result<(), ModelError> {
    let actual = sha256_file(path)?;
    if actual.eq_ignore_ascii_case(expected) {
        Ok(())
    } else {
        Err(ModelError::HashMismatch {
            file: path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string()),
            expected: expected.to_ascii_lowercase(),
            actual,
        })
    }
}

fn validate_url(url: &Url) -> Result<(), ModelError> {
    if url.scheme() != "https" {
        return Err(ModelError::HostNotAllowed(format!(
            "scheme {}",
            url.scheme()
        )));
    }
    let host = url
        .host_str()
        .ok_or_else(|| ModelError::InvalidUrl(url.to_string()))?;
    if !allowlist::host_allowed(host) {
        return Err(ModelError::HostNotAllowed(host.to_string()));
    }
    Ok(())
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(45))
        .timeout_write(Duration::from_secs(15))
        .redirects(0)
        .user_agent("Sado/0.1 (offline speech-to-text; user-initiated download)")
        .build()
}

fn download_url<F: FnMut(Progress)>(
    start: &str,
    spec: &ModelSpec,
    temp_path: &Path,
    source: &'static str,
    progress: &mut F,
) -> Result<(), ModelError> {
    let agent = agent();
    let mut current =
        Url::parse(start).map_err(|e| ModelError::InvalidUrl(format!("{start}: {e}")))?;
    for _ in 0..8 {
        validate_url(&current)?;
        let result = agent.get(current.as_str()).call();
        let response = match result {
            Ok(r) => r,
            Err(ureq::Error::Status(code, r)) if (300..400).contains(&code) => r,
            Err(ureq::Error::Status(code, _)) => {
                return Err(ModelError::Http(format!(
                    "HTTP {code} from {}",
                    current.host_str().unwrap_or("?")
                )));
            }
            Err(e) => return Err(ModelError::Http(e.to_string())),
        };
        let status = response.status();
        if (300..400).contains(&status) {
            let location = response
                .header("Location")
                .ok_or_else(|| ModelError::Http(format!("redirect {status} without Location")))?;
            current = current
                .join(location)
                .map_err(|e| ModelError::InvalidUrl(format!("{location}: {e}")))?;
            continue;
        }
        if status != 200 {
            return Err(ModelError::Http(format!(
                "HTTP {status} from {}",
                current.host_str().unwrap_or("?")
            )));
        }
        let total = response
            .header("Content-Length")
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(spec.size);
        if total > spec.size.saturating_add(1024) {
            return Err(ModelError::SizeMismatch {
                file: spec.filename.to_string(),
                expected: spec.size,
                actual: total,
            });
        }
        let mut reader = response.into_reader();
        let mut file = File::create(temp_path)?;
        let mut hash = Sha256::new();
        let mut buf = [0u8; 64 * 1024];
        let mut downloaded = 0u64;
        loop {
            let n = reader.read(&mut buf)?;
            if n == 0 {
                break;
            }
            downloaded += n as u64;
            if downloaded > spec.size.saturating_add(1024) {
                return Err(ModelError::TooLarge(downloaded));
            }
            hash.update(&buf[..n]);
            file.write_all(&buf[..n])?;
            progress(Progress {
                model_id: spec.id,
                source,
                downloaded,
                total: total.max(spec.size),
            });
        }
        file.flush()?;
        file.sync_all()?;
        drop(file);
        let actual = hex::encode(hash.finalize());
        if downloaded != spec.size {
            return Err(ModelError::SizeMismatch {
                file: spec.filename.to_string(),
                expected: spec.size,
                actual: downloaded,
            });
        }
        if !actual.eq_ignore_ascii_case(spec.sha256) {
            return Err(ModelError::HashMismatch {
                file: spec.filename.to_string(),
                expected: spec.sha256.to_string(),
                actual,
            });
        }
        return Ok(());
    }
    Err(ModelError::TooManyRedirects)
}

/// Decompresses a verified `.gz` file into its uncompressed form with a hard
/// size cap, then atomically renames it into place.
pub fn extract_verified(dir: &Path, spec: &ModelSpec) -> Result<PathBuf, ModelError> {
    fs::create_dir_all(dir)?;
    let out = manifest::extracted_path(dir, spec);
    if out.is_file() && fs::metadata(&out).map(|m| m.len() > 0).unwrap_or(false) {
        return Ok(out);
    }
    let gz = manifest::compressed_path(dir, spec);
    if !gz.is_file() {
        return Err(ModelError::NotInstalled(spec.id.to_string()));
    }
    verify_sha256(&gz, spec.sha256)?;
    let tmp = dir.join(format!(".{}.part", spec.extracted));
    let result = (|| -> Result<(), ModelError> {
        let input = File::open(&gz)?;
        let decoder = GzDecoder::new(input);
        let mut limited = decoder.take(spec.max_extracted.saturating_add(1));
        let mut output = File::create(&tmp)?;
        let mut buf = [0u8; 64 * 1024];
        let mut written = 0u64;
        loop {
            let n = limited
                .read(&mut buf)
                .map_err(|e| ModelError::Gzip(e.to_string()))?;
            if n == 0 {
                break;
            }
            written += n as u64;
            if written > spec.max_extracted {
                return Err(ModelError::TooLarge(spec.max_extracted));
            }
            output.write_all(&buf[..n])?;
        }
        output.flush()?;
        output.sync_all()?;
        if written == 0 {
            return Err(ModelError::Gzip("decompressed file is empty".into()));
        }
        Ok(())
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    fs::rename(&tmp, &out)?;
    Ok(out)
}

/// Ensures a model is present and decompressed. If only the compressed file
/// exists, it is verified and extracted. Never performs network I/O.
pub fn ensure_extracted(dir: &Path, id: &str) -> Result<PathBuf, ModelError> {
    let spec = manifest::spec(id).ok_or_else(|| ModelError::UnknownModel(id.to_string()))?;
    if is_installed(dir, id) {
        return Ok(manifest::extracted_path(dir, spec));
    }
    extract_verified(dir, spec)
}

/// Downloads, verifies and installs one model. Tries the pinned raw GitHub
/// source first, then the pinned Hugging Face source. The user must call
/// this only after an explicit action (never automatically on startup).
pub fn download_and_install<F: FnMut(Progress)>(
    dir: &Path,
    id: &str,
    mut progress: F,
) -> Result<PathBuf, ModelError> {
    let spec = manifest::spec(id).ok_or_else(|| ModelError::UnknownModel(id.to_string()))?;
    fs::create_dir_all(dir)?;
    if is_installed(dir, id) {
        return Ok(manifest::extracted_path(dir, spec));
    }
    let gz = manifest::compressed_path(dir, spec);
    if gz.is_file() && verify_sha256(&gz, spec.sha256).is_ok() {
        return extract_verified(dir, spec);
    }
    let temp = dir.join(format!(".{}.download", spec.filename));
    let sources: [(&'static str, String); 2] = [
        ("github", allowlist::github_url(spec.filename)),
        ("huggingface", allowlist::huggingface_url(spec.filename)),
    ];
    let mut last_error: Option<ModelError> = None;
    for (source, url) in sources {
        let _ = fs::remove_file(&temp);
        match download_url(&url, spec, &temp, source, &mut progress) {
            Ok(()) => {
                fs::rename(&temp, &gz)?;
                return extract_verified(dir, spec);
            }
            Err(e) => {
                let _ = fs::remove_file(&temp);
                last_error = Some(e);
            }
        }
    }
    Err(last_error.unwrap_or_else(|| ModelError::Http("all download sources failed".into())))
}

/// Imports a user-selected official `.gz` file from local storage (air-gapped
/// install). The SHA-256 must match the embedded manifest exactly.
pub fn import_file<F: FnMut(Progress)>(
    dir: &Path,
    id: &str,
    source_path: &Path,
    mut progress: F,
) -> Result<PathBuf, ModelError> {
    let spec = manifest::spec(id).ok_or_else(|| ModelError::UnknownModel(id.to_string()))?;
    fs::create_dir_all(dir)?;
    let meta = fs::metadata(source_path)?;
    if !meta.is_file() {
        return Err(ModelError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "selected path is not a file",
        )));
    }
    if meta.len() != spec.size {
        return Err(ModelError::SizeMismatch {
            file: spec.filename.to_string(),
            expected: spec.size,
            actual: meta.len(),
        });
    }
    let temp = dir.join(format!(".{}.import", spec.filename));
    let mut input = File::open(source_path)?;
    let mut output = File::create(&temp)?;
    let mut hash = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut copied = 0u64;
    loop {
        let n = input.read(&mut buf)?;
        if n == 0 {
            break;
        }
        copied += n as u64;
        if copied > spec.size {
            return Err(ModelError::TooLarge(copied));
        }
        hash.update(&buf[..n]);
        output.write_all(&buf[..n])?;
        progress(Progress {
            model_id: spec.id,
            source: "import",
            downloaded: copied,
            total: spec.size,
        });
    }
    output.flush()?;
    output.sync_all()?;
    drop(output);
    let actual = hex::encode(hash.finalize());
    if !actual.eq_ignore_ascii_case(spec.sha256) {
        let _ = fs::remove_file(&temp);
        return Err(ModelError::HashMismatch {
            file: spec.filename.to_string(),
            expected: spec.sha256.to_string(),
            actual,
        });
    }
    fs::rename(&temp, manifest::compressed_path(dir, spec))?;
    extract_verified(dir, spec)
}

/// Removes both compressed and extracted files for a model.
pub fn remove_model(dir: &Path, id: &str) -> Result<(), ModelError> {
    let spec = manifest::spec(id).ok_or_else(|| ModelError::UnknownModel(id.to_string()))?;
    for path in [
        manifest::compressed_path(dir, spec),
        manifest::extracted_path(dir, spec),
    ] {
        if path.exists() {
            fs::remove_file(path)?;
        }
    }
    Ok(())
}

/// Returns a snapshot of all manifest specs with installation status.
pub fn statuses(dir: &Path) -> Vec<(&'static ModelSpec, bool)> {
    SPECS.iter().map(|s| (s, is_installed(dir, s.id))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowlist_is_exact_and_https_only() {
        assert!(allowlist::host_allowed("raw.githubusercontent.com"));
        assert!(allowlist::host_allowed("huggingface.co"));
        assert!(!allowlist::host_allowed(
            "raw.githubusercontent.com.evil.test"
        ));
        assert!(!allowlist::host_allowed("example.com"));
        let good = Url::parse("https://huggingface.co/a/b").unwrap();
        assert!(validate_url(&good).is_ok());
        let bad = Url::parse("http://huggingface.co/a/b").unwrap();
        assert!(validate_url(&bad).is_err());
        let evil = Url::parse("https://github.com/a/b").unwrap();
        assert!(validate_url(&evil).is_err());
    }

    #[test]
    fn manifest_ids_are_unique_and_lowercase_hashes() {
        for (i, a) in SPECS.iter().enumerate() {
            assert_eq!(a.sha256.len(), 64);
            assert!(
                a.sha256
                    .chars()
                    .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
            );
            for b in SPECS.iter().skip(i + 1) {
                assert_ne!(a.id, b.id);
                assert_ne!(a.filename, b.filename);
            }
        }
    }

    #[test]
    fn unknown_model_is_rejected() {
        assert!(manifest::spec("nope").is_none());
        assert!(matches!(
            download_and_install(Path::new("."), "nope", |_| {}),
            Err(ModelError::UnknownModel(_))
        ));
    }
}
