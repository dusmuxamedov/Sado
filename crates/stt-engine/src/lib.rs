#![forbid(unsafe_code)]
//! Safe Rust wrapper around the vendored TinyASR library.
//!
//! TinyASR is a pure Rust, dependency-free inference library. Its public Rust
//! API is used directly; there is no C FFI and no `unsafe` in this crate.
//!
//! A dictation run is deliberately self-contained: [`run_dictation`] owns a
//! live [`tinyasr::Session`] for streaming partial text and, when the user
//! stops, runs the higher-accuracy full-context
//! [`tinyasr::Transcription`] over the recorded audio. A single loaded
//! [`tinyasr::Models`] instance is shared through an `Arc` and can serve
//! successive sessions.

use std::path::Path;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use thiserror::Error;
use tinyasr::{Event, Models, Options, Session, Transcription, Word};

pub use tinyasr::SAMPLE_RATE;

/// Errors produced by the speech engine.
#[derive(Debug, Error)]
pub enum SttError {
    #[error("model load failed: {0}")]
    Load(String),
    #[error("session could not start: {0}")]
    Session(String),
    #[error("transcription failed: {0}")]
    Transcription(String),
}

/// A loaded model is shared by the engine and by dictation threads.
pub type SharedModels = Arc<Models>;

/// One unit of 16 kHz mono f32 audio sent to a dictation worker.
#[derive(Debug)]
pub enum AudioInput {
    /// Mono 16 kHz samples in [-1, 1].
    Samples(Vec<f32>),
    /// Finish recording and produce the final full-context transcription.
    Stop,
    /// Abandon the recording without a final transcription.
    Cancel,
}

/// Events emitted by a dictation worker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SttEvent {
    /// Live partial text (committed sentences + open sentence + tail).
    Partial(String),
    /// Final full-context transcript before text post-processing.
    Final(String),
    /// The user cancelled; no final text.
    Cancelled,
    /// An error occurred.
    Error(String),
}

/// Options for one dictation run.
#[derive(Debug, Clone)]
pub struct RunOptions {
    /// TinyASR language code (for example `uz-Latin-Russian` or `uz-Cyrl`).
    pub lang: String,
    /// Prefer lower CPU usage on low-end devices.
    pub low_cpu: bool,
    /// Full-context beam width (TinyASR default is 4; 1 is greedy).
    pub beam: usize,
    /// Hard cap on recording length, in seconds. The run finalizes when hit.
    pub max_seconds: u32,
}

impl Default for RunOptions {
    fn default() -> Self {
        Self {
            lang: "uz-Latin-Russian".to_string(),
            low_cpu: false,
            beam: tinyasr::DEFAULT_BEAM,
            max_seconds: 600,
        }
    }
}

/// The shared engine handle. It can be kept alive for the lifetime of the
/// tray process or Android app; `unload` releases ~100–120 MiB of model RAM.
pub struct SttEngine {
    inner: Mutex<EngineState>,
    threads: usize,
    low_cpu: bool,
}

struct EngineState {
    models: Option<SharedModels>,
}

impl SttEngine {
    /// Creates an engine. `threads` is the TinyASR intra-op thread count.
    pub fn new(threads: usize, low_cpu: bool) -> Self {
        Self {
            inner: Mutex::new(EngineState { models: None }),
            threads: threads.max(1),
            low_cpu,
        }
    }

    /// Changes the thread count / low-CPU hint for future loads.
    pub fn configure(&mut self, threads: usize, low_cpu: bool) {
        self.threads = threads.max(1);
        self.low_cpu = low_cpu;
    }

    pub fn low_cpu(&self) -> bool {
        self.low_cpu
    }

    pub fn threads(&self) -> usize {
        self.threads
    }

    /// Loads the uncompressed `.tzf` recognizer and Silero VAD `.onnx`, and
    /// optionally binds the `.tpar` paragraph model. Reuses an already loaded
    /// instance when the same paths are requested.
    pub fn load(
        &self,
        asr_path: &Path,
        vad_path: &Path,
        para_path: Option<&Path>,
    ) -> Result<SharedModels, SttError> {
        if let Some(existing) = self.get() {
            return Ok(existing);
        }
        let mut models =
            Models::load_file(asr_path, vad_path).map_err(|e| SttError::Load(e.to_string()))?;
        if let Some(p) = para_path {
            if p.is_file() {
                models
                    .set_para_file(Some(p))
                    .map_err(|e| SttError::Load(e.to_string()))?;
            }
        }
        models.set_threads(self.threads);
        let arc = Arc::new(models);
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| SttError::Load("engine lock poisoned".into()))?;
        guard.models = Some(arc.clone());
        Ok(arc)
    }

    /// Updates the low-CPU flag while keeping the loaded model. (The flag is
    /// consumed per session through [`RunOptions`], so this is only a hint.)
    pub fn set_low_cpu(&mut self, low_cpu: bool) {
        self.low_cpu = low_cpu;
    }

    /// Returns the currently loaded model, if any.
    pub fn get(&self) -> Option<SharedModels> {
        self.inner.lock().ok().and_then(|g| g.models.clone())
    }

    /// True when a model is currently held in memory.
    pub fn is_loaded(&self) -> bool {
        self.get().is_some()
    }

    /// Releases the loaded models. Any active session keeps its own clone
    /// until it finishes.
    pub fn unload(&self) {
        if let Ok(mut g) = self.inner.lock() {
            g.models = None;
        }
    }
}

/// Picks the Uzbek language code present in a model's language list.
///
/// Latin modes prefer the mixed Uzbek/Russian variant (`uz-Latin-Russian`),
/// which TinyASR ships for Uzbek with Russian code-switching. Cyrillic mode
/// prefers `uz-Cyrl`. Falls back to any other `uz` variant.
pub fn choose_uzbek_language<'a>(langs: &[&'a str], cyrillic: bool) -> Option<&'a str> {
    let find = |name: &str| langs.iter().copied().find(|l| l.eq_ignore_ascii_case(name));
    if cyrillic {
        if let Some(l) = find("uz-Cyrl") {
            return Some(l);
        }
        if let Some(l) = find("uz-Latin-Russian") {
            return Some(l);
        }
    } else {
        if let Some(l) = find("uz-Latin-Russian") {
            return Some(l);
        }
        if let Some(l) = find("uz-Latn") {
            return Some(l);
        }
    }
    langs
        .iter()
        .copied()
        .find(|l| l.to_ascii_lowercase().starts_with("uz"))
}

/// Language code for the given output script, resolved against loaded models.
pub fn language_for_script(models: &Models, cyrillic: bool) -> Result<String, SttError> {
    let langs = models.langs();
    choose_uzbek_language(&langs, cyrillic)
        .map(|s| s.to_string())
        .ok_or_else(|| SttError::Session("model has no Uzbek language pack".into()))
}

/// Joins TinyASR words into readable text, honouring `join` (units without a
/// space before them).
pub fn join_words(words: &[Word]) -> String {
    let mut out = String::new();
    for (i, w) in words.iter().enumerate() {
        if i > 0
            && !w.join
            && !out.ends_with([' ', '\n', '\t'])
            && !w.text.starts_with([' ', '\n', '\t'])
        {
            out.push(' ');
        }
        out.push_str(&w.text);
    }
    out.trim().to_string()
}

fn words_text(committed: &[Word], open: &[Word], tail: &[Word]) -> String {
    let mut all: Vec<Word> = Vec::with_capacity(committed.len() + open.len() + tail.len());
    all.extend_from_slice(committed);
    all.extend_from_slice(open);
    all.extend_from_slice(tail);
    join_words(&all)
}

fn handle_events(
    events: Vec<Event>,
    committed: &mut Vec<Word>,
    last_partial: &mut String,
    tx: &Sender<SttEvent>,
) {
    for ev in events {
        match ev {
            Event::Commit(ws) => committed.extend(ws),
            Event::Replace(ws) => *committed = ws,
            Event::Partial { open, tail } => {
                let text = words_text(committed, &open, &tail);
                if text != *last_partial {
                    *last_partial = text.clone();
                    let _ = tx.send(SttEvent::Partial(text));
                }
            }
            Event::Eou { .. } => {}
        }
    }
}

/// Runs one complete dictation session on the calling thread.
///
/// The caller typically spawns this on a dedicated worker thread and sends
/// [`AudioInput`] messages from the audio capture callback / UI. The function
/// blocks until `Stop`, `Cancel`, channel closure, or the recording cap.
pub fn run_dictation(
    models: SharedModels,
    opts: RunOptions,
    audio_rx: Receiver<AudioInput>,
    tx: Sender<SttEvent>,
) {
    let mut session = match Session::new(
        &models,
        &opts.lang,
        Options {
            low_cpu: opts.low_cpu,
            beam: opts.beam.max(1),
            ..Options::default()
        },
    ) {
        Ok(s) => s,
        Err(e) => {
            let _ = tx.send(SttEvent::Error(e));
            return;
        }
    };

    let mut committed: Vec<Word> = Vec::new();
    let mut last_partial = String::new();
    let mut audio: Vec<f32> = Vec::new();
    let max_samples = (opts.max_seconds as usize).saturating_mul(SAMPLE_RATE as usize);
    let mut cancelled = false;
    let mut reached_cap = false;

    loop {
        match audio_rx.recv() {
            Ok(AudioInput::Samples(chunk)) => {
                if chunk.is_empty() {
                    continue;
                }
                if audio.len() + chunk.len() > max_samples {
                    let room = max_samples.saturating_sub(audio.len());
                    if room > 0 {
                        audio.extend_from_slice(&chunk[..room]);
                        let evs = session.push(&chunk[..room]);
                        handle_events(evs, &mut committed, &mut last_partial, &tx);
                    }
                    reached_cap = true;
                    break;
                }
                audio.extend_from_slice(&chunk);
                let evs = session.push(&chunk);
                handle_events(evs, &mut committed, &mut last_partial, &tx);
            }
            Ok(AudioInput::Stop) => break,
            Ok(AudioInput::Cancel) => {
                cancelled = true;
                break;
            }
            Err(_) => break,
        }
    }

    if cancelled {
        let _ = tx.send(SttEvent::Cancelled);
        return;
    }

    // Drain the live session's final events, then release its state.
    let finish_events = session.finish();
    handle_events(finish_events, &mut committed, &mut last_partial, &tx);
    drop(session);

    if audio.is_empty() || reached_cap && audio.len() < (SAMPLE_RATE as usize / 5) {
        let _ = tx.send(SttEvent::Final(String::new()));
        return;
    }

    // Higher-accuracy full-context second pass over the complete recording.
    let mut transcription = match Transcription::new(&models, &opts.lang, opts.beam.max(1)) {
        Ok(t) => t,
        Err(e) => {
            // Fall back to the live committed words if the second pass cannot start.
            let fallback = join_words(&committed);
            if fallback.is_empty() {
                let _ = tx.send(SttEvent::Error(e));
            } else {
                let _ = tx.send(SttEvent::Final(fallback));
            }
            return;
        }
    };
    transcription.push(&audio);
    transcription.finish();
    let mut words: Vec<Word> = Vec::new();
    for piece in transcription.by_ref() {
        words.extend(piece);
    }
    let final_text = if words.is_empty() {
        join_words(&committed)
    } else {
        join_words(&words)
    };
    let _ = tx.send(SttEvent::Final(final_text));
}

/// Streaming mono resampler for microphone input at arbitrary rates.
///
/// Downsampling uses a box/average filter over the input window (a simple
/// anti-alias low-pass), upsampling uses overlap-weighted interpolation. It is
/// deterministic, allocation-light and requires no external crate.
pub struct MonoResampler {
    step: f64,
    pos: f64,
    buf: Vec<f32>,
}

impl MonoResampler {
    pub fn new(input_rate: u32, output_rate: u32) -> Self {
        let step = if output_rate == 0 {
            1.0
        } else {
            input_rate as f64 / output_rate as f64
        };
        Self {
            step: step.max(1e-6),
            pos: 0.0,
            buf: Vec::new(),
        }
    }

    pub fn reset(&mut self) {
        self.pos = 0.0;
        self.buf.clear();
    }

    /// Pushes mono input samples and returns resampled mono output samples.
    pub fn push(&mut self, mono: &[f32]) -> Vec<f32> {
        self.buf.extend_from_slice(mono);
        let mut out = Vec::new();
        loop {
            let start = self.pos;
            let end = start + self.step;
            if end > self.buf.len() as f64 {
                break;
            }
            let i0 = start.floor() as usize;
            let i1 = (end.ceil() as usize).min(self.buf.len());
            let mut sum = 0.0f64;
            let mut weight = 0.0f64;
            for (i, sample) in self.buf.iter().enumerate().take(i1).skip(i0) {
                let a = (i as f64).max(start);
                let b = ((i + 1) as f64).min(end);
                let overlap = (b - a).max(0.0);
                if overlap > 0.0 {
                    sum += *sample as f64 * overlap;
                    weight += overlap;
                }
            }
            out.push(if weight > 1e-12 {
                (sum / weight) as f32
            } else {
                0.0
            });
            self.pos = end;
            if out.len() > 1_000_000 {
                break;
            }
        }
        let drain = self.pos.floor() as usize;
        if drain > 0 {
            let n = drain.min(self.buf.len());
            self.buf.drain(..n);
            self.pos -= n as f64;
        }
        if self.pos < 0.0 {
            self.pos = 0.0;
        }
        out
    }
}

/// Downmixes interleaved audio to mono by averaging channels.
pub fn downmix(interleaved: &[f32], channels: usize) -> Vec<f32> {
    let ch = channels.max(1);
    if ch == 1 {
        return interleaved.to_vec();
    }
    interleaved
        .chunks(ch)
        .map(|frame| frame.iter().copied().sum::<f32>() / frame.len() as f32)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choose_uzbek_language_prefers_mixed_then_cyrillic() {
        let langs = ["en", "uz-Latn", "uz-Latin-Russian", "uz-Cyrl"];
        assert_eq!(
            choose_uzbek_language(&langs, false),
            Some("uz-Latin-Russian")
        );
        assert_eq!(choose_uzbek_language(&langs, true), Some("uz-Cyrl"));
        assert_eq!(
            choose_uzbek_language(&["en", "uz-Latn"], false),
            Some("uz-Latn")
        );
        assert_eq!(choose_uzbek_language(&["en"], false), None);
    }

    #[test]
    fn join_words_respects_join_flag() {
        let w = |text: &str, join: bool| Word {
            text: text.to_string(),
            start: 0.0,
            end: 0.0,
            join,
        };
        let words = vec![w("salom", false), w("dunyo", false), w("!", true)];
        assert_eq!(join_words(&words), "salom dunyo!");
    }

    #[test]
    fn resampler_48k_to_16k_averages_triplets() {
        let mut r = MonoResampler::new(48_000, 16_000);
        let input: Vec<f32> = (0..480).map(|i| i as f32).collect();
        let out = r.push(&input);
        assert_eq!(out.len(), 160);
        assert!((out[0] - 1.0).abs() < 1e-5);
        assert!((out[1] - 4.0).abs() < 1e-5);
    }

    #[test]
    fn resampler_passthrough_same_rate() {
        let mut r = MonoResampler::new(16_000, 16_000);
        let input: Vec<f32> = (0..16).map(|i| i as f32 * 0.1).collect();
        assert_eq!(r.push(&input), input);
    }

    #[test]
    fn downmix_averages_channels() {
        let out = downmix(&[1.0, 3.0, 2.0, 4.0], 2);
        assert_eq!(out, vec![2.0, 3.0]);
    }
}
