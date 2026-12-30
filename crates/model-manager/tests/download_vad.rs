//! Opt-in real network test for the single network chokepoint.
//! Run with SADO_DOWNLOAD_TEST=1 and SADO_DOWNLOAD_DIR set. It downloads the
//! small Silero VAD helper through model_manager (GitHub pinned source first,
//! Hugging Face fallback), verifies SHA-256 and extracts it.

use std::path::PathBuf;
use std::time::Instant;

#[test]
fn download_and_verify_vad() {
    if std::env::var("SADO_DOWNLOAD_TEST").ok().as_deref() != Some("1") {
        eprintln!("skipped: SADO_DOWNLOAD_TEST is not 1");
        return;
    }
    let dir = std::env::var("SADO_DOWNLOAD_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir().join("sado-download-test"));
    let t0 = Instant::now();
    let mut last_print = 0u64;
    let path = model_manager::download_and_install(&dir, "vad", |p| {
        if p.downloaded.saturating_sub(last_print) >= 256 * 1024 {
            last_print = p.downloaded;
            eprintln!(
                "{} {}: {} / {} bytes",
                p.model_id, p.source, p.downloaded, p.total
            );
        }
    })
    .expect("download vad");
    let len = std::fs::metadata(&path).expect("metadata").len();
    assert!(
        len > 1_000_000,
        "decompressed VAD should be > 1 MB, got {len}"
    );
    let gz = path.with_file_name("silero_vad.onnx.gz");
    assert!(
        gz.is_file(),
        "compressed original must be kept for re-verification"
    );
    eprintln!(
        "downloaded {} bytes in {:?} -> {:?}",
        len,
        t0.elapsed(),
        path
    );
    assert!(model_manager::is_installed(&dir, "vad"));
    // Second call must be instant and must not touch the network.
    let t1 = Instant::now();
    let again = model_manager::download_and_install(&dir, "vad", |_| {}).expect("cached vad");
    assert_eq!(path, again);
    assert!(t1.elapsed().as_millis() < 1000);
}
