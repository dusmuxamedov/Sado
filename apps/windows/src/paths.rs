#![forbid(unsafe_code)]
//! Shared application paths for the Windows shell.

use std::path::PathBuf;

pub struct AppPaths {
    pub models_dir: PathBuf,
    pub db_path: PathBuf,
    pub data_dir: PathBuf,
}

/// Returns the per-user paths. `SADO_DATA_DIR` overrides everything for
/// isolated local testing.
pub fn app_paths() -> AppPaths {
    if let Ok(root) = std::env::var("SADO_DATA_DIR") {
        let root = PathBuf::from(root);
        return AppPaths {
            models_dir: root.join("models"),
            db_path: root.join("sado.db"),
            data_dir: root,
        };
    }
    let local = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".to_string());
    let roaming = std::env::var("APPDATA").unwrap_or_else(|_| local.clone());
    let data_dir = PathBuf::from(&local).join("Sado");
    AppPaths {
        models_dir: data_dir.join("models"),
        db_path: PathBuf::from(&roaming).join("Sado").join("sado.db"),
        data_dir,
    }
}

pub fn log_line(message: &str) {
    let dir = app_paths().data_dir;
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("sado.log");
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        use std::io::Write;
        let _ = writeln!(f, "{message}");
    }
}
