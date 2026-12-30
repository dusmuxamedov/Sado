//! Sado for Windows: one binary with a tray/audio mode and an on-demand
//! settings/UI mode (`--settings`). The tray process never loads egui/GPU
//! resources; settings runs in its own short-lived process so the idle tray
//! process stays within the memory budget.

#![allow(unsafe_code)] // Windows FFI lives only in `win_app` and `settings_ui`.

mod i18n;
mod paths;
mod settings_ui;
mod win_app;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("Sado {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "Sado {} — offline Uzbek speech-to-text for Windows",
            env!("CARGO_PKG_VERSION")
        );
        println!();
        println!("Usage:");
        println!("  sado                    run the tray agent and global hotkeys");
        println!(
            "  sado --settings[=TAB]   open settings (home, models, history, dictionary, snippets, settings, privacy)"
        );
        println!("  sado --version          print version");
        println!();
        println!("Data (per-user): %LOCALAPPDATA%\\Sado (models, logs), %APPDATA%\\Sado (SQLite)");
        return ExitCode::SUCCESS;
    }

    let mut settings_tab: Option<String> = None;
    for a in &args {
        if a == "--settings" {
            settings_tab.get_or_insert_with(|| "home".to_string());
        } else if let Some(v) = a.strip_prefix("--settings=") {
            settings_tab = Some(v.to_string());
        }
    }

    if let Some(tab) = settings_tab {
        match settings_ui::run(&tab) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                paths::log_line(&format!("settings failed: {e}"));
                eprintln!("Sado settings error: {e}");
                ExitCode::FAILURE
            }
        }
    } else {
        match win_app::run_tray() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                paths::log_line(&format!("tray failed: {e}"));
                eprintln!("Sado error: {e}");
                ExitCode::FAILURE
            }
        }
    }
}
