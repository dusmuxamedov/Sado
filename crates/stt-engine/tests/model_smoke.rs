//! Optional real-model smoke test. Runs only when SADO_TEST_MODELS_DIR is set
//! and contains extracted files: uz.tzf, silero_vad.onnx, tinypar.tpar.
//! It proves the vendored TinyASR model loads and a streaming + final pass
//! completes without panicking. No audio is shipped in the repository.

use std::sync::Arc;
use std::time::Instant;
use stt_engine::{SAMPLE_RATE, choose_uzbek_language};

#[test]
fn load_models_and_transcribe_silence() {
    let Ok(dir) = std::env::var("SADO_TEST_MODELS_DIR") else {
        eprintln!("skipped: SADO_TEST_MODELS_DIR is not set");
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    let asr = dir.join("uz.tzf");
    let vad = dir.join("silero_vad.onnx");
    if !asr.is_file() || !vad.is_file() {
        eprintln!("skipped: extracted model files not present in {dir:?}");
        return;
    }
    let t0 = Instant::now();
    let mut models = tinyasr::Models::load_file(&asr, &vad).expect("load tinyasr models");
    let para = dir.join("tinypar.tpar");
    if para.is_file() {
        models.set_para_file(Some(&para)).expect("load tinypar");
    }
    models.set_threads(4);
    let load_ms = t0.elapsed().as_millis();
    let langs = models.langs();
    let lang = choose_uzbek_language(&langs, false)
        .expect("uzbek language code")
        .to_string();
    assert!(
        langs.contains(&"uz-Cyrl"),
        "uz-Cyrl expected in the Uzbek pack"
    );
    println!("loaded models in {load_ms} ms; langs={langs:?}; chosen={lang}");

    let models = Arc::new(models);
    let audio = vec![0.0f32; SAMPLE_RATE as usize]; // 1 second of silence
    let mut session = tinyasr::Session::new(
        &models,
        &lang,
        tinyasr::Options {
            low_cpu: false,
            ..Default::default()
        },
    )
    .expect("session");
    let ev1 = session.push(&audio);
    let ev2 = session.finish();
    println!("session events: push={} finish={}", ev1.len(), ev2.len());
    assert!(ev1.len() + ev2.len() < 100);

    let t1 = Instant::now();
    let mut tr =
        tinyasr::Transcription::new(&models, &lang, tinyasr::DEFAULT_BEAM).expect("transcription");
    tr.push(&audio);
    tr.finish();
    let mut words = Vec::new();
    for piece in tr.by_ref() {
        words.extend(piece);
    }
    let final_ms = t1.elapsed().as_millis();
    println!("silence final pass: {final_ms} ms, words={}", words.len());
    assert!(
        words.len() < 20,
        "silence must not produce a long transcript: {words:?}"
    );
}
