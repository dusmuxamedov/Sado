//! On-demand settings UI (runs in its own process via `sado --settings`).
//! Model downloads happen only when the user clicks a button; progress is
//! shown per model. The tray process is notified to reload settings after a
//! save.

use crate::i18n::I18n;
use crate::paths;
use crate::win_app::WM_APP_RELOAD;
use app_core::AppCore;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};
use storage::{HistoryEntry, Settings};
use text_pipeline::{DictionaryEntry, Snippet};
use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW};

const NOTO_SANS: &[u8] = include_bytes!("../../../assets/fonts/NotoSans-Regular.ttf");

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Home,
    Models,
    History,
    Dictionary,
    Snippets,
    Settings,
    Privacy,
}

impl Tab {
    fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "models" | "languages" => Tab::Models,
            "history" => Tab::History,
            "dictionary" => Tab::Dictionary,
            "snippets" => Tab::Snippets,
            "settings" => Tab::Settings,
            "privacy" | "trust" => Tab::Privacy,
            _ => Tab::Home,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Tab::Home => "tab_home",
            Tab::Models => "tab_models",
            Tab::History => "tab_history",
            Tab::Dictionary => "tab_dictionary",
            Tab::Snippets => "tab_snippets",
            Tab::Settings => "tab_settings",
            Tab::Privacy => "tab_privacy",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum JobKind {
    Download,
    Import,
}

enum JobMsg {
    Progress {
        id: String,
        downloaded: u64,
        total: u64,
    },
    Done {
        id: String,
        kind: JobKind,
        result: Result<(), String>,
    },
}

enum JobState {
    Running {
        kind: JobKind,
        downloaded: u64,
        total: u64,
    },
}

struct Toast {
    text: String,
    at: Instant,
}

struct SettingsApp {
    core: AppCore,
    models_dir: PathBuf,
    i18n: I18n,
    tab: Tab,
    settings: Settings,
    dictionary: Vec<DictionaryEntry>,
    snippets: Vec<Snippet>,
    history: Vec<HistoryEntry>,
    job_tx: Sender<JobMsg>,
    job_rx: Receiver<JobMsg>,
    jobs: HashMap<String, JobState>,
    toast: Option<Toast>,
}

fn setup_style(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "noto_sans".to_owned(),
        egui::FontData::from_static(NOTO_SANS).into(),
    );
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "noto_sans".to_owned());
    fonts
        .families
        .entry(egui::FontFamily::Monospace)
        .or_default()
        .push("noto_sans".to_owned());
    ctx.set_fonts(fonts);

    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = egui::Color32::from_rgb(10, 15, 22);
    visuals.window_fill = egui::Color32::from_rgb(14, 21, 31);
    visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(22, 32, 44);
    visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(30, 46, 60);
    visuals.widgets.active.bg_fill = egui::Color32::from_rgb(16, 92, 105);
    visuals.selection.bg_fill = egui::Color32::from_rgb(17, 110, 125);
    visuals.hyperlink_color = egui::Color32::from_rgb(94, 234, 212);
    ctx.set_visuals(visuals);
}

impl SettingsApp {
    fn new(core: AppCore, tab: &str) -> Self {
        let settings = core.settings().unwrap_or_default();
        let i18n = I18n::new(&settings.ui_language);
        let dictionary = core.dictionary().unwrap_or_default();
        let snippets = core.snippets().unwrap_or_default();
        let history = core.history(2000).unwrap_or_default();
        let (job_tx, job_rx) = mpsc::channel();
        Self {
            models_dir: core.models_dir().to_path_buf(),
            core,
            i18n,
            tab: Tab::parse(tab),
            settings,
            dictionary,
            snippets,
            history,
            job_tx,
            job_rx,
            jobs: HashMap::new(),
            toast: None,
        }
    }

    fn toast(&mut self, text: impl Into<String>) {
        self.toast = Some(Toast {
            text: text.into(),
            at: Instant::now(),
        });
    }

    fn notify_tray(&self) {
        let class: Vec<u16> = "SadoTrayWindow"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            let hwnd = FindWindowW(class.as_ptr(), std::ptr::null());
            if hwnd != 0 {
                PostMessageW(hwnd, WM_APP_RELOAD, 0, 0);
            }
        }
    }

    fn save_settings(&mut self) {
        let h = &self.settings;
        if h.hotkey_hold.trim().is_empty()
            || h.hotkey_toggle.trim().is_empty()
            || h.hotkey_cancel.trim().is_empty()
            || h.hotkey_paste_last.trim().is_empty()
            || h.hotkey_hold == h.hotkey_toggle
            || h.hotkey_hold == h.hotkey_cancel
            || h.hotkey_hold == h.hotkey_paste_last
            || h.hotkey_toggle == h.hotkey_cancel
            || h.hotkey_toggle == h.hotkey_paste_last
            || h.hotkey_cancel == h.hotkey_paste_last
        {
            let msg = self.i18n.t("hotkey_invalid");
            self.toast(msg);
            return;
        }
        match self.core.save_settings(&self.settings) {
            Ok(saved) => {
                self.settings = saved;
                self.i18n.set_lang(&self.settings.ui_language);
                self.notify_tray();
                self.history = self.core.history(2000).unwrap_or_default();
                let msg = self.i18n.t("saved");
                self.toast(msg);
            }
            Err(e) => {
                let msg = format!("{}: {e}", self.i18n.t("error"));
                self.toast(msg);
            }
        }
    }

    fn reload_history(&mut self) {
        self.history = self.core.history(2000).unwrap_or_default();
    }

    fn start_download(&mut self, id: String) {
        if self.jobs.contains_key(&id) {
            return;
        }
        self.jobs.insert(
            id.clone(),
            JobState::Running {
                kind: JobKind::Download,
                downloaded: 0,
                total: 0,
            },
        );
        let dir = self.models_dir.clone();
        let tx = self.job_tx.clone();
        let id2 = id.clone();
        std::thread::spawn(move || {
            let progress_tx = tx.clone();
            let progress_id = id2.clone();
            let result = model_manager::download_and_install(&dir, &id2, |p| {
                let _ = progress_tx.send(JobMsg::Progress {
                    id: progress_id.clone(),
                    downloaded: p.downloaded,
                    total: p.total,
                });
            });
            let _ = tx.send(JobMsg::Done {
                id: id2,
                kind: JobKind::Download,
                result: result.map(|_| ()).map_err(|e| e.to_string()),
            });
        });
    }

    fn start_import(&mut self, id: String) {
        if self.jobs.contains_key(&id) {
            return;
        }
        let title = self.i18n.t("model_import_title");
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Sado model (*.gz)", &["gz"])
            .set_title(&title)
            .pick_file()
        else {
            return;
        };
        self.jobs.insert(
            id.clone(),
            JobState::Running {
                kind: JobKind::Import,
                downloaded: 0,
                total: 0,
            },
        );
        let dir = self.models_dir.clone();
        let tx = self.job_tx.clone();
        let id2 = id.clone();
        std::thread::spawn(move || {
            let progress_tx = tx.clone();
            let progress_id = id2.clone();
            let result = model_manager::import_file(&dir, &id2, &path, |p| {
                let _ = progress_tx.send(JobMsg::Progress {
                    id: progress_id.clone(),
                    downloaded: p.downloaded,
                    total: p.total,
                });
            });
            let _ = tx.send(JobMsg::Done {
                id: id2,
                kind: JobKind::Import,
                result: result.map(|_| ()).map_err(|e| e.to_string()),
            });
        });
    }

    fn remove_model(&mut self, id: &str) {
        match model_manager::remove_model(&self.models_dir, id) {
            Ok(()) => {
                let msg = self.i18n.t("model_remove_ok");
                self.toast(msg);
            }
            Err(e) => {
                let msg = format!("{}: {e}", self.i18n.t("error"));
                self.toast(msg);
            }
        }
    }

    fn poll_jobs(&mut self, ctx: &egui::Context) {
        loop {
            match self.job_rx.try_recv() {
                Ok(JobMsg::Progress {
                    id,
                    downloaded,
                    total,
                }) => {
                    if let Some(JobState::Running {
                        downloaded: d,
                        total: t,
                        ..
                    }) = self.jobs.get_mut(&id)
                    {
                        *d = downloaded;
                        *t = total;
                    }
                    ctx.request_repaint_after(Duration::from_millis(100));
                }
                Ok(JobMsg::Done { id, kind, result }) => {
                    self.jobs.remove(&id);
                    match result {
                        Ok(()) => {
                            let key = match kind {
                                JobKind::Download => "saved",
                                JobKind::Import => "model_import_ok",
                            };
                            let msg = self.i18n.t(key);
                            self.toast(msg);
                        }
                        Err(e) => {
                            let base = match kind {
                                JobKind::Download => self.i18n.t("download_failed"),
                                JobKind::Import => self.i18n.t("model_import_fail"),
                            };
                            self.toast(format!("{base}: {e}"));
                        }
                    }
                    ctx.request_repaint();
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => break,
            }
        }
        if !self.jobs.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
        if let Some(t) = &self.toast {
            if t.at.elapsed() > Duration::from_secs(5) {
                self.toast = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(400));
            }
        }
    }

    fn top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.heading(self.i18n.t("app_name"));
                ui.label(egui::RichText::new(self.i18n.t("tagline")).weak());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    for tab in [
                        Tab::Privacy,
                        Tab::Settings,
                        Tab::Snippets,
                        Tab::Dictionary,
                        Tab::History,
                        Tab::Models,
                        Tab::Home,
                    ] {
                        let selected = self.tab == tab;
                        if ui
                            .selectable_label(selected, self.i18n.t(tab.key()))
                            .clicked()
                        {
                            self.tab = tab;
                        }
                    }
                });
            });
            ui.add_space(6.0);
        });
    }

    fn ui_home(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.heading(self.i18n.t("home_title"));
        ui.label(self.i18n.t("tagline"));
        ui.add_space(8.0);
        let ready = self.core.models_ready();
        if ready {
            ui.colored_label(
                egui::Color32::from_rgb(94, 234, 212),
                self.i18n.t("home_models_ready"),
            );
        } else {
            ui.colored_label(
                egui::Color32::from_rgb(251, 191, 36),
                self.i18n.t("home_models_missing"),
            );
            if ui.button(self.i18n.t("home_go_models")).clicked() {
                self.tab = Tab::Models;
            }
        }
        ui.add_space(12.0);
        ui.label(self.i18n.t("home_desc_windows"));
        ui.add_space(8.0);
        ui.label(egui::RichText::new(self.i18n.t("windows_hotkey_hint")).weak());
        ui.add_space(12.0);
        ui.separator();
        ui.label(egui::RichText::new(self.i18n.t("script_title")).strong());
        ui.horizontal(|ui| {
            ui.selectable_value(
                &mut self.settings.script,
                "latin_new".to_string(),
                self.i18n.t("script_new"),
            );
            ui.selectable_value(
                &mut self.settings.script,
                "latin_old".to_string(),
                self.i18n.t("script_old"),
            );
            ui.selectable_value(
                &mut self.settings.script,
                "cyrillic".to_string(),
                self.i18n.t("script_cyrillic"),
            );
            if ui.button(self.i18n.t("save")).clicked() {
                self.save_settings();
            }
        });
        ui.label(egui::RichText::new(self.i18n.t("script_desc")).weak());
    }

    fn ui_models(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.heading(self.i18n.t("models_title"));
        ui.label(self.i18n.t("models_desc"));
        ui.label(egui::RichText::new(self.i18n.t("model_download_hint")).weak());
        ui.add_space(10.0);
        let statuses = self.core.model_statuses();
        let ready = self.core.models_ready();
        if ready {
            ui.colored_label(
                egui::Color32::from_rgb(94, 234, 212),
                self.i18n.t("model_ready_note"),
            );
        } else {
            ui.colored_label(
                egui::Color32::from_rgb(251, 191, 36),
                self.i18n.t("model_missing_note"),
            );
        }
        ui.add_space(8.0);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for st in statuses {
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            ui.heading(&st.title);
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if st.installed {
                                        ui.colored_label(
                                            egui::Color32::from_rgb(94, 234, 212),
                                            self.i18n.t("model_installed"),
                                        );
                                    } else {
                                        ui.colored_label(
                                            egui::Color32::from_rgb(251, 191, 36),
                                            self.i18n.t("model_not_installed"),
                                        );
                                    }
                                },
                            );
                        });
                        ui.label(&st.description);
                        ui.label(
                            egui::RichText::new(format!(
                                "{}: {:.1} MB · {}: {}…",
                                self.i18n.t("model_upload_size"),
                                st.size as f64 / 1_048_576.0,
                                self.i18n.t("model_sha"),
                                &st.sha256[..16.min(st.sha256.len())]
                            ))
                            .weak()
                            .small(),
                        );
                        if let Some(JobState::Running {
                            kind,
                            downloaded,
                            total,
                        }) = self.jobs.get(&st.id)
                        {
                            let frac = if *total > 0 {
                                (*downloaded as f32 / *total as f32).clamp(0.0, 1.0)
                            } else {
                                0.0
                            };
                            let label = match kind {
                                JobKind::Download => self.i18n.t("model_downloading"),
                                JobKind::Import => self.i18n.t("loading"),
                            };
                            ui.add(egui::ProgressBar::new(frac).text(format!(
                                "{}  {:.1} / {:.1} MB",
                                label,
                                *downloaded as f64 / 1_048_576.0,
                                (*total).max(st.size) as f64 / 1_048_576.0
                            )));
                        } else {
                            ui.horizontal(|ui| {
                                if !st.installed
                                    && ui.button(self.i18n.t("model_download")).clicked()
                                {
                                    self.start_download(st.id.clone());
                                }
                                if ui.button(self.i18n.t("model_import")).clicked() {
                                    self.start_import(st.id.clone());
                                }
                                if st.installed && ui.button(self.i18n.t("model_remove")).clicked()
                                {
                                    self.remove_model(&st.id);
                                }
                            });
                        }
                    });
                    ui.add_space(6.0);
                }
            });
    }

    fn ui_history(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.heading(self.i18n.t("history_title"));
        let mut settings_changed = false;
        ui.checkbox(
            &mut self.settings.history_enabled,
            self.i18n.t("history_enabled"),
        );
        ui.label(egui::RichText::new(self.i18n.t("history_enabled_desc")).weak());
        ui.horizontal(|ui| {
            ui.label(self.i18n.t("history_limit"));
            ui.add(egui::DragValue::new(&mut self.settings.history_limit).range(1..=5000));
            if ui.button(self.i18n.t("save")).clicked() {
                settings_changed = true;
            }
        });
        let _ = settings_changed;
        ui.horizontal(|ui| {
            if ui.button(self.i18n.t("refresh")).clicked() {
                self.reload_history();
            }
            if ui.button(self.i18n.t("history_clear")).clicked() {
                let _ = self.core.clear_history();
                self.reload_history();
                let msg = self.i18n.t("history_deleted");
                self.toast(msg);
            }
            if ui.button(self.i18n.t("history_export")).clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("sado-history.json")
                    .save_file()
                {
                    match serde_json::to_string_pretty(&self.history)
                        .map_err(|e| e.to_string())
                        .and_then(|json| std::fs::write(&path, json).map_err(|e| e.to_string()))
                    {
                        Ok(()) => {
                            let msg = self.i18n.t("history_exported");
                            self.toast(msg);
                        }
                        Err(e) => {
                            let msg = format!("{}: {e}", self.i18n.t("error"));
                            self.toast(msg);
                        }
                    }
                }
            }
        });
        ui.separator();
        if !self.settings.history_enabled {
            ui.label(egui::RichText::new(self.i18n.t("history_enabled_desc")).weak());
        }
        if self.history.is_empty() {
            ui.label(self.i18n.t("history_empty"));
        } else {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for h in &self.history {
                        ui.group(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(h.text.replace('\n', " ")).strong());
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.small_button(self.i18n.t("copy")).clicked() {
                                            ui.ctx().copy_text(h.text.clone());
                                        }
                                    },
                                );
                            });
                        });
                    }
                });
        }
    }

    fn ui_dictionary(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.heading(self.i18n.t("dictionary_title"));
        ui.label(self.i18n.t("dictionary_desc"));
        ui.add_space(8.0);
        let mut remove_idx: Option<usize> = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .max_height(430.0)
            .show(ui, |ui| {
                if self.dictionary.is_empty() {
                    ui.label(self.i18n.t("dictionary_empty"));
                }
                for (i, e) in self.dictionary.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut e.from)
                                .hint_text(self.i18n.t("dictionary_from"))
                                .desired_width(220.0),
                        );
                        ui.label("→");
                        ui.add(
                            egui::TextEdit::singleline(&mut e.to)
                                .hint_text(self.i18n.t("dictionary_to"))
                                .desired_width(260.0),
                        );
                        ui.checkbox(&mut e.case_sensitive, self.i18n.t("dictionary_case"));
                        if ui.small_button(self.i18n.t("remove")).clicked() {
                            remove_idx = Some(i);
                        }
                    });
                }
            });
        if let Some(i) = remove_idx {
            self.dictionary.remove(i);
        }
        ui.horizontal(|ui| {
            if ui.button(self.i18n.t("add")).clicked() {
                self.dictionary.push(DictionaryEntry {
                    from: String::new(),
                    to: String::new(),
                    case_sensitive: false,
                });
            }
            if ui.button(self.i18n.t("save")).clicked() {
                match self.core.replace_dictionary(&self.dictionary) {
                    Ok(()) => {
                        let msg = self.i18n.t("dictionary_saved");
                        self.toast(msg);
                    }
                    Err(e) => {
                        let msg = format!("{}: {e}", self.i18n.t("error"));
                        self.toast(msg);
                    }
                }
            }
        });
    }

    fn ui_snippets(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.heading(self.i18n.t("snippets_title"));
        ui.label(self.i18n.t("snippets_desc"));
        ui.add_space(8.0);
        let mut remove_idx: Option<usize> = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .max_height(430.0)
            .show(ui, |ui| {
                if self.snippets.is_empty() {
                    ui.label(self.i18n.t("snippets_empty"));
                }
                for (i, s) in self.snippets.iter_mut().enumerate() {
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut s.trigger)
                                    .hint_text(self.i18n.t("snippets_trigger"))
                                    .desired_width(260.0),
                            );
                            if ui.small_button(self.i18n.t("remove")).clicked() {
                                remove_idx = Some(i);
                            }
                        });
                        ui.add(
                            egui::TextEdit::multiline(&mut s.expansion)
                                .hint_text(self.i18n.t("snippets_expansion"))
                                .desired_width(f32::INFINITY)
                                .desired_rows(2),
                        );
                    });
                }
            });
        if let Some(i) = remove_idx {
            self.snippets.remove(i);
        }
        ui.horizontal(|ui| {
            if ui.button(self.i18n.t("add")).clicked() {
                self.snippets.push(Snippet {
                    trigger: String::new(),
                    expansion: String::new(),
                });
            }
            if ui.button(self.i18n.t("save")).clicked() {
                match self.core.replace_snippets(&self.snippets) {
                    Ok(()) => {
                        let msg = self.i18n.t("snippets_saved");
                        self.toast(msg);
                    }
                    Err(e) => {
                        let msg = format!("{}: {e}", self.i18n.t("error"));
                        self.toast(msg);
                    }
                }
            }
        });
    }

    fn ui_settings(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.heading(self.i18n.t("settings_title"));
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.label(egui::RichText::new(self.i18n.t("settings_language")).strong());
                ui.horizontal(|ui| {
                    for code in ["uz", "ru", "en"] {
                        let label = self.i18n.lang_label(code);
                        if ui
                            .selectable_label(self.settings.ui_language == code, label)
                            .clicked()
                        {
                            self.settings.ui_language = code.to_string();
                            self.i18n.set_lang(code);
                        }
                    }
                });
                ui.add_space(6.0);
                ui.label(egui::RichText::new(self.i18n.t("script_title")).strong());
                ui.horizontal(|ui| {
                    ui.selectable_value(
                        &mut self.settings.script,
                        "latin_new".to_string(),
                        self.i18n.t("script_new"),
                    );
                    ui.selectable_value(
                        &mut self.settings.script,
                        "latin_old".to_string(),
                        self.i18n.t("script_old"),
                    );
                    ui.selectable_value(
                        &mut self.settings.script,
                        "cyrillic".to_string(),
                        self.i18n.t("script_cyrillic"),
                    );
                });
                ui.label(egui::RichText::new(self.i18n.t("script_desc")).weak());
                ui.separator();

                ui.label(egui::RichText::new(self.i18n.t("settings_behavior")).strong());
                ui.checkbox(
                    &mut self.settings.filler_removal,
                    self.i18n.t("filler_removal"),
                );
                ui.label(egui::RichText::new(self.i18n.t("filler_removal_desc")).weak());
                ui.checkbox(&mut self.settings.low_cpu, self.i18n.t("low_cpu"));
                ui.label(egui::RichText::new(self.i18n.t("low_cpu_desc")).weak());
                ui.checkbox(
                    &mut self.settings.launch_on_login,
                    self.i18n.t("launch_on_login"),
                );
                ui.horizontal(|ui| {
                    ui.label(self.i18n.t("idle_unload"));
                    ui.add(
                        egui::DragValue::new(&mut self.settings.idle_unload_secs).range(0..=86_400),
                    );
                });
                ui.label(egui::RichText::new(self.i18n.t("idle_unload_desc")).weak());
                ui.horizontal(|ui| {
                    ui.label(self.i18n.t("beam"));
                    ui.add(egui::Slider::new(&mut self.settings.beam, 1..=8));
                });
                ui.separator();

                ui.label(egui::RichText::new(self.i18n.t("insert_method")).strong());
                egui::ComboBox::from_id_salt("insert_method")
                    .selected_text(match self.settings.insert_method.as_str() {
                        "sendinput" => self.i18n.t("insert_sendinput"),
                        "clipboard" => self.i18n.t("insert_clipboard"),
                        _ => self.i18n.t("insert_auto"),
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.settings.insert_method,
                            "auto".to_string(),
                            self.i18n.t("insert_auto"),
                        );
                        ui.selectable_value(
                            &mut self.settings.insert_method,
                            "sendinput".to_string(),
                            self.i18n.t("insert_sendinput"),
                        );
                        ui.selectable_value(
                            &mut self.settings.insert_method,
                            "clipboard".to_string(),
                            self.i18n.t("insert_clipboard"),
                        );
                    });
                ui.checkbox(
                    &mut self.settings.clipboard_fallback,
                    self.i18n.t("clipboard_fallback"),
                );
                ui.separator();

                ui.label(egui::RichText::new(self.i18n.t("hotkeys")).strong());
                ui.label(egui::RichText::new(self.i18n.t("windows_hotkey_hint")).weak());
                egui::Grid::new("hotkey_grid")
                    .num_columns(2)
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| {
                        ui.label(self.i18n.t("hotkey_hold"));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.settings.hotkey_hold)
                                .desired_width(220.0),
                        );
                        ui.end_row();
                        ui.label(self.i18n.t("hotkey_toggle"));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.settings.hotkey_toggle)
                                .desired_width(220.0),
                        );
                        ui.end_row();
                        ui.label(self.i18n.t("hotkey_cancel"));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.settings.hotkey_cancel)
                                .desired_width(220.0),
                        );
                        ui.end_row();
                        ui.label(self.i18n.t("hotkey_paste_last"));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.settings.hotkey_paste_last)
                                .desired_width(220.0),
                        );
                        ui.end_row();
                    });
                ui.horizontal(|ui| {
                    ui.label(self.i18n.t("hotkey_mode"));
                    ui.selectable_value(
                        &mut self.settings.hotkey_mode,
                        "hold".to_string(),
                        self.i18n.t("hotkey_mode_hold"),
                    );
                    ui.selectable_value(
                        &mut self.settings.hotkey_mode,
                        "toggle".to_string(),
                        self.i18n.t("hotkey_mode_toggle"),
                    );
                });
                if self.settings.hotkeys_paused {
                    ui.colored_label(
                        egui::Color32::from_rgb(251, 191, 36),
                        self.i18n.t("hotkeys_paused"),
                    );
                }
                ui.add_space(10.0);
                if ui.button(self.i18n.t("save")).clicked() {
                    self.save_settings();
                }
            });
    }

    fn ui_privacy(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.heading(self.i18n.t("privacy_title"));
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.label(egui::RichText::new(self.i18n.t("privacy_zero_telemetry")).strong());
                ui.label(self.i18n.t("privacy_offline"));
                ui.add_space(8.0);
                ui.label(egui::RichText::new(self.i18n.t("privacy_network")).strong());
                ui.label(egui::RichText::new(self.i18n.t("privacy_storage")).weak());
                ui.separator();
                ui.label(egui::RichText::new(self.i18n.t("privacy_permissions")).strong());
                ui.label(format!("• {}", self.i18n.t("privacy_perm_mic")));
                ui.label(format!("• {}", self.i18n.t("privacy_perm_net")));
                ui.label(format!("• {}", self.i18n.t("privacy_perm_fgs")));
                ui.label(format!("• {}", self.i18n.t("privacy_perm_overlay")));
                ui.label(format!("• {}", self.i18n.t("privacy_perm_notif")));
                ui.separator();
                ui.label(egui::RichText::new(self.i18n.t("privacy_license")).weak());
                ui.label(format!(
                    "{}: {}",
                    self.i18n.t("version_label"),
                    env!("CARGO_PKG_VERSION")
                ));
                ui.label(format!("{}: MIT", self.i18n.t("license_label")));
                ui.label(format!(
                    "{}: github.com/dusmuxamedov/Sado",
                    self.i18n.t("about_models")
                ));
                ui.separator();
                ui.label(egui::RichText::new(self.i18n.t("privacy_audit_title")).strong());
                ui.label(egui::RichText::new(self.i18n.t("privacy_audit_prompt")).monospace());
                if ui.button(self.i18n.t("privacy_audit_copy")).clicked() {
                    let prompt = self.i18n.t("privacy_audit_prompt");
                    ui.ctx().copy_text(prompt);
                    let msg = self.i18n.t("privacy_audit_copied");
                    self.toast(msg);
                }
                ui.add_space(8.0);
                ui.label(egui::RichText::new(self.i18n.t("android_about_desc")).weak());
            });
    }
}

impl eframe::App for SettingsApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_jobs(ctx);
        self.top_bar(ctx);
        egui::CentralPanel::default().show(ctx, |ui| {
            if let Some(t) = &self.toast {
                ui.horizontal(|ui| {
                    ui.colored_label(egui::Color32::from_rgb(94, 234, 212), &t.text);
                });
            }
            match self.tab {
                Tab::Home => self.ui_home(ui),
                Tab::Models => self.ui_models(ui),
                Tab::History => self.ui_history(ui),
                Tab::Dictionary => self.ui_dictionary(ui),
                Tab::Snippets => self.ui_snippets(ui),
                Tab::Settings => self.ui_settings(ui),
                Tab::Privacy => self.ui_privacy(ui),
            }
        });
    }
}

pub fn run(tab: &str) -> Result<(), String> {
    let p = paths::app_paths();
    let core = AppCore::open(&p.models_dir, &p.db_path, 4, false).map_err(|e| e.to_string())?;
    let app = SettingsApp::new(core, tab);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1000.0, 700.0])
            .with_min_inner_size([820.0, 560.0])
            .with_title("Sado"),
        ..Default::default()
    };
    eframe::run_native(
        "Sado",
        options,
        Box::new(move |cc| {
            setup_style(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| e.to_string())
}
