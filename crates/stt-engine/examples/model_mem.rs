//! Measurement helper: loads the Uzbek pack + helpers and holds them for a few
//! seconds so an external process monitor can record Working Set memory.
//! Not shipped in any release artifact.
fn main() {
    let dir = std::env::args()
        .nth(1)
        .expect("usage: model_mem <extracted-models-dir>");
    let dir = std::path::PathBuf::from(dir);
    let t0 = std::time::Instant::now();
    let mut models = tinyasr::Models::load_file(dir.join("uz.tzf"), dir.join("silero_vad.onnx"))
        .expect("load models");
    if dir.join("tinypar.tpar").is_file() {
        models
            .set_para_file(Some(&dir.join("tinypar.tpar")))
            .expect("tinypar");
    }
    models.set_threads(4);
    println!("loaded in {:?}; langs={:?}", t0.elapsed(), models.langs());
    std::thread::sleep(std::time::Duration::from_secs(10));
}
