//! Embedded model manifest.
//!
//! The application never fetches a manifest from the network. These values
//! were computed from the official TinyASR files at the pinned commit and
//! Hugging Face revision (see `NOTICE` and `THIRD_PARTY_NOTICES.md`).
//!
//! Only the Uzbek pack and the two small helper models are needed because
//! Sado is an Uzbek-only speech-to-text application. The TinyASR language
//! identification model (`tinylid`) is intentionally not shipped.

/// One downloadable model file and its verification metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelSpec {
    /// Stable identifier used by UI, storage and JNI bridges.
    pub id: &'static str,
    /// Official compressed filename, also used as the URL path segment.
    pub filename: &'static str,
    /// Decompressed filename expected by the TinyASR Rust API.
    pub extracted: &'static str,
    /// Exact compressed byte length.
    pub size: u64,
    /// Exact SHA-256 of the compressed file (lowercase hex).
    pub sha256: &'static str,
    /// Safety cap for the decompressed file, in bytes.
    pub max_extracted: u64,
    /// Human-readable Uzbek title.
    pub title: &'static str,
    /// Human-readable description in Uzbek.
    pub description: &'static str,
}

/// All models Sado may download or import. No other file is accepted.
pub const SPECS: &[ModelSpec] = &[
    ModelSpec {
        id: "uz",
        filename: "uz.tzf.gz",
        extracted: "uz.tzf",
        size: 34_192_850,
        sha256: "525696fb30a35ca5adb5615faec55553f451b9c2aa5401b33fa15bec2ae833b6",
        max_extracted: 96 * 1024 * 1024,
        title: "O'zbek tili modeli",
        description: "O'zbek tili (lotin, aralash va kirill) uchun TinyASR modeli (~34 MB).",
    },
    ModelSpec {
        id: "vad",
        filename: "silero_vad.onnx.gz",
        extracted: "silero_vad.onnx",
        size: 1_936_861,
        sha256: "4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13",
        max_extracted: 16 * 1024 * 1024,
        title: "Silero VAD",
        description: "Nutq va sukunatni ajratuvchi yordamchi model (~1.9 MB, MIT).",
    },
    ModelSpec {
        id: "tinypar",
        filename: "tinypar.tpar.gz",
        extracted: "tinypar.tpar",
        size: 714_848,
        sha256: "e8b35212b43fd673de7fd86ced813fe44a2b126132a52b1c394d227e04917f4c",
        max_extracted: 8 * 1024 * 1024,
        title: "TinyPAR",
        description: "Uzun matnni abzaslarga bo'luvchi yordamchi model (~0.7 MB).",
    },
];

/// Looks up a model by stable id.
pub fn spec(id: &str) -> Option<&'static ModelSpec> {
    SPECS.iter().find(|s| s.id == id)
}

/// Returns the compressed file path inside a models directory.
pub fn compressed_path(dir: &std::path::Path, spec: &ModelSpec) -> std::path::PathBuf {
    dir.join(spec.filename)
}

/// Returns the decompressed file path inside a models directory.
pub fn extracted_path(dir: &std::path::Path, spec: &ModelSpec) -> std::path::PathBuf {
    dir.join(spec.extracted)
}
