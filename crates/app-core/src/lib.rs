#![forbid(unsafe_code)]
//! Shared orchestration facade for the Windows and Android shells.
//!
//! This crate contains no platform code and no network code of its own. All
//! HTTP downloads go through `model-manager`, all text post-processing through
//! `text-pipeline`, all persistence through `storage`, and all speech
//! recognition through `stt-engine`.

use model_manager::{ModelError, ModelSpec, Progress};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};
use std::thread::JoinHandle;
use storage::{HistoryEntry, Settings, Storage, StorageError};
use stt_engine::{AudioInput, RunOptions, SharedModels, SttEngine, SttError, SttEvent};
use text_pipeline::{DictionaryEntry, PipelineOptions, Snippet, UzbekScript};
use thiserror::Error;

/// Errors from the application core.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("storage error: {0}")]
    Storage(#[from] StorageError),
    #[error("model error: {0}")]
    Model(#[from] ModelError),
    #[error("speech engine error: {0}")]
    Stt(#[from] SttError),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("model is not installed: {0}")]
    ModelNotInstalled(String),
    #[error("invalid setting: {0}")]
    InvalidSetting(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// Model status exposed to the settings UI.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ModelStatus {
    pub id: String,
    pub filename: String,
    pub title: String,
    pub description: String,
    pub size: u64,
    pub sha256: String,
    pub installed: bool,
}

/// Application facade shared by both platforms.
pub struct AppCore {
    models_dir: PathBuf,
    storage: Storage,
    engine: SttEngine,
}

impl AppCore {
    /// Opens the application core with persistent storage.
    pub fn open(
        models_dir: impl Into<PathBuf>,
        db_path: impl AsRef<Path>,
        threads: usize,
        low_cpu: bool,
    ) -> Result<Self, AppError> {
        let storage = Storage::open(db_path)?;
        Ok(Self {
            models_dir: models_dir.into(),
            storage,
            engine: SttEngine::new(threads, low_cpu),
        })
    }

    /// Test / preview constructor using in-memory storage.
    pub fn open_in_memory(
        models_dir: impl Into<PathBuf>,
        threads: usize,
    ) -> Result<Self, AppError> {
        let storage = Storage::open_in_memory()?;
        Ok(Self {
            models_dir: models_dir.into(),
            storage,
            engine: SttEngine::new(threads, false),
        })
    }

    pub fn models_dir(&self) -> &Path {
        &self.models_dir
    }

    pub fn storage(&self) -> &Storage {
        &self.storage
    }

    // ------------------------------------------------------------------
    // Settings
    // ------------------------------------------------------------------

    pub fn settings(&self) -> Result<Settings, AppError> {
        Ok(self.storage.get_settings()?)
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<Settings, AppError> {
        let normalized = settings.clone().normalized();
        self.storage.save_settings(&normalized)?;
        Ok(normalized)
    }

    pub fn settings_json(&self) -> Result<String, AppError> {
        Ok(serde_json::to_string_pretty(&self.settings()?)?)
    }

    pub fn save_settings_json(&self, json: &str) -> Result<Settings, AppError> {
        let parsed: Settings = serde_json::from_str(json)?;
        self.save_settings(&parsed)
    }

    pub fn script(&self) -> Result<UzbekScript, AppError> {
        let s = self.settings()?;
        Ok(UzbekScript::parse(&s.script).unwrap_or_default())
    }

    // ------------------------------------------------------------------
    // Dictionary / snippets / history
    // ------------------------------------------------------------------

    pub fn dictionary(&self) -> Result<Vec<DictionaryEntry>, AppError> {
        Ok(self.storage.list_dictionary()?)
    }

    pub fn replace_dictionary(&self, entries: &[DictionaryEntry]) -> Result<(), AppError> {
        self.storage.replace_dictionary(entries)?;
        Ok(())
    }

    pub fn dictionary_json(&self) -> Result<String, AppError> {
        Ok(serde_json::to_string(&self.dictionary()?)?)
    }

    pub fn replace_dictionary_json(&self, json: &str) -> Result<(), AppError> {
        let entries: Vec<DictionaryEntry> = serde_json::from_str(json)?;
        self.replace_dictionary(&entries)
    }

    pub fn snippets(&self) -> Result<Vec<Snippet>, AppError> {
        Ok(self.storage.list_snippets()?)
    }

    pub fn replace_snippets(&self, snippets: &[Snippet]) -> Result<(), AppError> {
        self.storage.replace_snippets(snippets)?;
        Ok(())
    }

    pub fn snippets_json(&self) -> Result<String, AppError> {
        Ok(serde_json::to_string(&self.snippets()?)?)
    }

    pub fn replace_snippets_json(&self, json: &str) -> Result<(), AppError> {
        let snippets: Vec<Snippet> = serde_json::from_str(json)?;
        self.replace_snippets(&snippets)
    }

    pub fn history(&self, limit: i64) -> Result<Vec<HistoryEntry>, AppError> {
        Ok(self.storage.list_history(limit)?)
    }

    pub fn history_json(&self, limit: i64) -> Result<String, AppError> {
        Ok(serde_json::to_string(&self.history(limit)?)?)
    }

    pub fn add_history(&self, text: &str) -> Result<Option<i64>, AppError> {
        Ok(self.storage.add_history(text)?)
    }

    pub fn clear_history(&self) -> Result<(), AppError> {
        self.storage.clear_history()?;
        Ok(())
    }

    // ------------------------------------------------------------------
    // Models
    // ------------------------------------------------------------------

    pub fn model_statuses(&self) -> Vec<ModelStatus> {
        model_manager::statuses(&self.models_dir)
            .into_iter()
            .map(|(spec, installed)| ModelStatus {
                id: spec.id.to_string(),
                filename: spec.filename.to_string(),
                title: spec.title.to_string(),
                description: spec.description.to_string(),
                size: spec.size,
                sha256: spec.sha256.to_string(),
                installed,
            })
            .collect()
    }

    pub fn models_ready(&self) -> bool {
        model_manager::is_installed(&self.models_dir, "uz")
            && model_manager::is_installed(&self.models_dir, "vad")
    }

    /// Explicit user-initiated download. Never called automatically by startup.
    pub fn download_model<F: FnMut(Progress)>(
        &self,
        id: &str,
        progress: F,
    ) -> Result<PathBuf, AppError> {
        Ok(model_manager::download_and_install(
            &self.models_dir,
            id,
            progress,
        )?)
    }

    /// Explicit manual import of an official `.gz` file.
    pub fn import_model<F: FnMut(Progress)>(
        &self,
        id: &str,
        source_path: &Path,
        progress: F,
    ) -> Result<PathBuf, AppError> {
        Ok(model_manager::import_file(
            &self.models_dir,
            id,
            source_path,
            progress,
        )?)
    }

    pub fn remove_model(&self, id: &str) -> Result<(), AppError> {
        // A model must not be removable while loaded models still reference it.
        self.engine.unload();
        Ok(model_manager::remove_model(&self.models_dir, id)?)
    }

    /// Loads the Uzbek pack and helper models into memory, or returns the
    /// already loaded instance. `threads` must match the value passed at open.
    pub fn load_models(&self) -> Result<(SharedModels, String, String), AppError> {
        let asr = model_manager::ensure_extracted(&self.models_dir, "uz")?;
        let vad = model_manager::ensure_extracted(&self.models_dir, "vad")?;
        let para = model_manager::installed_path(&self.models_dir, "tinypar");
        let models = self.engine.load(&asr, &vad, para.as_deref())?;
        let script = self.script()?;
        let lang = stt_engine::language_for_script(&models, script == UzbekScript::Cyrillic)?;
        Ok((models, lang, script.as_str().to_string()))
    }

    pub fn is_model_loaded(&self) -> bool {
        self.engine.is_loaded()
    }

    pub fn unload_models(&self) {
        self.engine.unload();
    }

    // ------------------------------------------------------------------
    // Dictation
    // ------------------------------------------------------------------

    /// Spawns a dictation worker thread. Audio is fed by the platform shell
    /// as 16 kHz mono f32 chunks; events (Partial/Final/Cancelled/Error) are
    /// delivered through `events_tx`.
    pub fn spawn_dictation(
        &self,
        audio_rx: Receiver<AudioInput>,
        events_tx: Sender<SttEvent>,
    ) -> Result<JoinHandle<()>, AppError> {
        let (models, lang, _script) = self.load_models()?;
        let settings = self.settings()?;
        let opts = RunOptions {
            lang,
            low_cpu: settings.low_cpu,
            beam: settings.beam.max(1) as usize,
            max_seconds: 600,
        };
        Ok(std::thread::spawn(move || {
            stt_engine::run_dictation(models, opts, audio_rx, events_tx);
        }))
    }

    /// Applies the current settings, personal dictionary and snippets to a
    /// raw TinyASR transcript.
    pub fn post_process(&self, raw: &str) -> Result<String, AppError> {
        let settings = self.settings()?;
        let script = UzbekScript::parse(&settings.script).unwrap_or_default();
        let dict = self.dictionary()?;
        let snippets = self.snippets()?;
        let opts = PipelineOptions {
            script,
            remove_fillers: settings.filler_removal,
        };
        Ok(text_pipeline::process(raw, &opts, &dict, &snippets))
    }

    /// Convenience: post-processes `raw`, optionally records it to history
    /// (only if enabled), and returns the final text.
    pub fn finalize_text(&self, raw: &str) -> Result<String, AppError> {
        let text = self.post_process(raw)?;
        if !text.trim().is_empty() {
            let _ = self.add_history(&text)?;
        }
        Ok(text)
    }
}

/// Exposes the manifest for UI tooltips without duplicating constants.
pub fn manifest_specs() -> &'static [ModelSpec] {
    model_manager::manifest::SPECS
}

/// Shared models type re-exported for platform shells.
pub type SharedModelsHandle = Arc<tinyasr::Models>;

#[cfg(test)]
mod tests {
    use super::*;
    use text_pipeline::{DictionaryEntry, Snippet};

    #[test]
    fn default_pipeline_uses_new_latin_and_foreign_quotes() {
        let core = AppCore::open_in_memory("nonexistent-models", 2).unwrap();
        let out = core.post_process("Men bugun voobshche ishlamadim").unwrap();
        assert_eq!(out, "Men bugun \"вообще\" işlamadim");
    }

    #[test]
    fn settings_json_roundtrip_and_script_switch() {
        let core = AppCore::open_in_memory("nonexistent-models", 2).unwrap();
        let mut s = core.settings().unwrap();
        s.script = "cyrillic".into();
        s.ui_language = "ru".into();
        s.history_enabled = true;
        core.save_settings_json(&serde_json::to_string(&s).unwrap())
            .unwrap();
        let loaded: Settings = serde_json::from_str(&core.settings_json().unwrap()).unwrap();
        assert_eq!(loaded.script, "cyrillic");
        assert_eq!(loaded.ui_language, "ru");
        assert_eq!(core.script().unwrap(), UzbekScript::Cyrillic);
        let out = core.post_process("Salom, вообще, yaxshi").unwrap();
        assert_eq!(out, "Салом, \"вообще\", яхши");
    }

    #[test]
    fn dictionary_snippets_history_via_core() {
        let core = AppCore::open_in_memory("nonexistent-models", 2).unwrap();
        let dict = vec![DictionaryEntry {
            from: "sado".into(),
            to: "Sado".into(),
            case_sensitive: true,
        }];
        core.replace_dictionary_json(&serde_json::to_string(&dict).unwrap())
            .unwrap();
        let snippets = vec![Snippet {
            trigger: "salom".into(),
            expansion: "Assalomu alaykum".into(),
        }];
        core.replace_snippets_json(&serde_json::to_string(&snippets).unwrap())
            .unwrap();
        let mut s = core.settings().unwrap();
        s.script = "latin_old".into();
        s.history_enabled = true;
        core.save_settings(&s).unwrap();
        assert_eq!(
            core.finalize_text("sado salom").unwrap(),
            "Sado Assalomu alaykum"
        );
        let hist = core.history(10).unwrap();
        assert_eq!(hist.len(), 1);
        assert_eq!(hist[0].text, "Sado Assalomu alaykum");
        core.clear_history().unwrap();
        assert!(core.history(10).unwrap().is_empty());
    }

    #[test]
    fn model_statuses_lists_manifest() {
        let core = AppCore::open_in_memory("nonexistent-models", 2).unwrap();
        let st = core.model_statuses();
        assert_eq!(st.len(), 3);
        assert!(st.iter().any(|m| m.id == "uz"));
        assert!(st.iter().all(|m| !m.installed));
    }
}
