#![allow(unsafe_code)]
//! Thin JNI bridge for the Android shell.
//!
//! No policy lives here: every operation delegates to `app-core`,
//! `model-manager` (the only network crate) or `stt-engine`. The bridge only
//! converts JNI values to/from Rust and keeps the active dictation channels
//! and the last model-download status.

use app_core::AppCore;
use jni::JNIEnv;
use jni::objects::{JClass, JShortArray, JString};
use jni::sys::{jboolean, jint, jstring};
use serde::Serialize;
use serde_json::{Value, json};
use std::path::Path;
use std::ptr;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use stt_engine::{AudioInput, SttEvent};

struct SessionChannels {
    audio_tx: Option<Sender<AudioInput>>,
    evt_rx: Option<Receiver<SttEvent>>,
}

struct JniState {
    core: Option<Arc<AppCore>>,
    session: Option<SessionChannels>,
}

fn state() -> &'static Mutex<JniState> {
    static STATE: OnceLock<Mutex<JniState>> = OnceLock::new();
    STATE.get_or_init(|| {
        Mutex::new(JniState {
            core: None,
            session: None,
        })
    })
}

#[derive(Debug, Clone, Serialize, Default)]
struct DownloadStatus {
    id: String,
    kind: String,
    running: bool,
    done: bool,
    downloaded: u64,
    total: u64,
    error: Option<String>,
}

fn download_status() -> &'static Mutex<DownloadStatus> {
    static STATUS: OnceLock<Mutex<DownloadStatus>> = OnceLock::new();
    STATUS.get_or_init(|| Mutex::new(DownloadStatus::default()))
}

fn jstr_to_string(env: &mut JNIEnv, s: &JString) -> Option<String> {
    env.get_string(s).ok().map(|v| v.into())
}

fn to_jstring(env: &JNIEnv, s: &str) -> jstring {
    match env.new_string(s) {
        Ok(js) => js.into_raw(),
        Err(_) => ptr::null_mut(),
    }
}

fn core_clone() -> Option<Arc<AppCore>> {
    state().lock().ok().and_then(|g| g.core.clone())
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_uz_dusmuxamedov_sado_native_Native_initCore(
    mut env: JNIEnv,
    _class: JClass,
    data_dir: JString,
    _cache_dir: JString,
) -> jstring {
    let Some(dir) = jstr_to_string(&mut env, &data_dir) else {
        return to_jstring(&env, "invalid data directory");
    };
    if let Ok(g) = state().lock() {
        if g.core.is_some() {
            return ptr::null_mut();
        }
    }
    let root = std::path::PathBuf::from(dir);
    let models = root.join("models");
    let db = root.join("sado.db");
    let threads = std::thread::available_parallelism()
        .map(|n| n.get().min(4))
        .unwrap_or(4)
        .max(1);
    match AppCore::open(&models, &db, threads, false) {
        Ok(core) => {
            if let Ok(mut g) = state().lock() {
                g.core = Some(Arc::new(core));
            }
            ptr::null_mut()
        }
        Err(e) => to_jstring(&env, &e.to_string()),
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_uz_dusmuxamedov_sado_native_Native_settingsJson(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    let json = core_clone()
        .and_then(|c| c.settings_json().ok())
        .unwrap_or_else(|| "{}".to_string());
    to_jstring(&env, &json)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_uz_dusmuxamedov_sado_native_Native_saveSettingsJson(
    mut env: JNIEnv,
    _class: JClass,
    json: JString,
) -> jboolean {
    let Some(text) = jstr_to_string(&mut env, &json) else {
        return 0;
    };
    let ok = core_clone().is_some_and(|c| c.save_settings_json(&text).is_ok());
    if ok { 1 } else { 0 }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_uz_dusmuxamedov_sado_native_Native_isModelsReady(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    if core_clone().is_some_and(|c| c.models_ready()) {
        1
    } else {
        0
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_uz_dusmuxamedov_sado_native_Native_modelStatusesJson(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    let json = core_clone()
        .map(|c| c.model_statuses())
        .and_then(|s| serde_json::to_string(&s).ok())
        .unwrap_or_else(|| "[]".to_string());
    to_jstring(&env, &json)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_uz_dusmuxamedov_sado_native_Native_getDictionaryJson(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    let json = core_clone()
        .and_then(|c| c.dictionary_json().ok())
        .unwrap_or_else(|| "[]".to_string());
    to_jstring(&env, &json)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_uz_dusmuxamedov_sado_native_Native_saveDictionaryJson(
    mut env: JNIEnv,
    _class: JClass,
    json: JString,
) -> jboolean {
    let Some(text) = jstr_to_string(&mut env, &json) else {
        return 0;
    };
    if core_clone().is_some_and(|c| c.replace_dictionary_json(&text).is_ok()) {
        1
    } else {
        0
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_uz_dusmuxamedov_sado_native_Native_getSnippetsJson(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    let json = core_clone()
        .and_then(|c| c.snippets_json().ok())
        .unwrap_or_else(|| "[]".to_string());
    to_jstring(&env, &json)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_uz_dusmuxamedov_sado_native_Native_saveSnippetsJson(
    mut env: JNIEnv,
    _class: JClass,
    json: JString,
) -> jboolean {
    let Some(text) = jstr_to_string(&mut env, &json) else {
        return 0;
    };
    if core_clone().is_some_and(|c| c.replace_snippets_json(&text).is_ok()) {
        1
    } else {
        0
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_uz_dusmuxamedov_sado_native_Native_getHistoryJson(
    env: JNIEnv,
    _class: JClass,
    limit: jint,
) -> jstring {
    let json = core_clone()
        .and_then(|c| c.history_json(limit as i64).ok())
        .unwrap_or_else(|| "[]".to_string());
    to_jstring(&env, &json)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_uz_dusmuxamedov_sado_native_Native_clearHistory(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    if core_clone().is_some_and(|c| c.clear_history().is_ok()) {
        1
    } else {
        0
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_uz_dusmuxamedov_sado_native_Native_removeModel(
    mut env: JNIEnv,
    _class: JClass,
    id: JString,
) -> jboolean {
    let Some(id) = jstr_to_string(&mut env, &id) else {
        return 0;
    };
    if core_clone().is_some_and(|c| c.remove_model(&id).is_ok()) {
        1
    } else {
        0
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_uz_dusmuxamedov_sado_native_Native_downloadModelStart(
    mut env: JNIEnv,
    _class: JClass,
    id: JString,
) -> jboolean {
    let Some(id) = jstr_to_string(&mut env, &id) else {
        return 0;
    };
    let Some(core) = core_clone() else {
        return 0;
    };
    {
        let Ok(mut st) = download_status().lock() else {
            return 0;
        };
        if st.running {
            return 0;
        }
        *st = DownloadStatus {
            id: id.clone(),
            kind: "download".to_string(),
            running: true,
            done: false,
            downloaded: 0,
            total: 0,
            error: None,
        };
    }
    std::thread::spawn(move || {
        let result = core.download_model(&id, |p| {
            if let Ok(mut st) = download_status().lock() {
                if st.running {
                    st.downloaded = p.downloaded;
                    st.total = p.total;
                }
            }
        });
        if let Ok(mut st) = download_status().lock() {
            st.running = false;
            st.done = true;
            st.error = result.err().map(|e| e.to_string());
            if st.error.is_none() {
                st.downloaded = st.total;
            }
        }
    });
    1
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_uz_dusmuxamedov_sado_native_Native_importModelStart(
    mut env: JNIEnv,
    _class: JClass,
    id: JString,
    path: JString,
) -> jboolean {
    let Some(id) = jstr_to_string(&mut env, &id) else {
        return 0;
    };
    let Some(path) = jstr_to_string(&mut env, &path) else {
        return 0;
    };
    let Some(core) = core_clone() else {
        return 0;
    };
    {
        let Ok(mut st) = download_status().lock() else {
            return 0;
        };
        if st.running {
            return 0;
        }
        *st = DownloadStatus {
            id: id.clone(),
            kind: "import".to_string(),
            running: true,
            done: false,
            downloaded: 0,
            total: 0,
            error: None,
        };
    }
    std::thread::spawn(move || {
        let result = core.import_model(&id, Path::new(&path), |p| {
            if let Ok(mut st) = download_status().lock() {
                if st.running {
                    st.downloaded = p.downloaded;
                    st.total = p.total;
                }
            }
        });
        if let Ok(mut st) = download_status().lock() {
            st.running = false;
            st.done = true;
            st.error = result.err().map(|e| e.to_string());
            if st.error.is_none() {
                st.downloaded = st.total;
            }
        }
    });
    1
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_uz_dusmuxamedov_sado_native_Native_downloadPoll(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    let json = download_status()
        .lock()
        .ok()
        .and_then(|st| serde_json::to_string(&*st).ok())
        .unwrap_or_else(|| "{}".to_string());
    to_jstring(&env, &json)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_uz_dusmuxamedov_sado_native_Native_startSession(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    let Some(core) = core_clone() else {
        return 0;
    };
    let Ok(mut g) = state().lock() else { return 0 };
    if g.session.is_some() {
        return 0;
    }
    let (audio_tx, audio_rx) = mpsc::channel::<AudioInput>();
    let (evt_tx, evt_rx) = mpsc::channel::<SttEvent>();
    match core.spawn_dictation(audio_rx, evt_tx) {
        Ok(_handle) => {
            g.session = Some(SessionChannels {
                audio_tx: Some(audio_tx),
                evt_rx: Some(evt_rx),
            });
            1
        }
        Err(_) => 0,
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_uz_dusmuxamedov_sado_native_Native_pushAudio(
    env: JNIEnv,
    _class: JClass,
    samples: JShortArray,
) -> jboolean {
    let Ok(g) = state().lock() else { return 0 };
    let Some(sess) = g.session.as_ref() else {
        return 0;
    };
    let Some(tx) = sess.audio_tx.as_ref() else {
        return 0;
    };
    let Ok(len) = env.get_array_length(&samples) else {
        return 0;
    };
    if len <= 0 {
        return 1;
    }
    let mut buf = vec![0i16; len as usize];
    if env.get_short_array_region(&samples, 0, &mut buf).is_err() {
        return 0;
    }
    let f: Vec<f32> = buf.into_iter().map(|s| s as f32 / 32768.0).collect();
    if tx.send(AudioInput::Samples(f)).is_ok() {
        1
    } else {
        0
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_uz_dusmuxamedov_sado_native_Native_stopSession(
    _env: JNIEnv,
    _class: JClass,
) {
    if let Ok(mut g) = state().lock() {
        if let Some(sess) = g.session.as_mut() {
            if let Some(tx) = sess.audio_tx.take() {
                let _ = tx.send(AudioInput::Stop);
            }
        }
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_uz_dusmuxamedov_sado_native_Native_cancelSession(
    _env: JNIEnv,
    _class: JClass,
) {
    if let Ok(mut g) = state().lock() {
        if let Some(mut sess) = g.session.take() {
            if let Some(tx) = sess.audio_tx.take() {
                let _ = tx.send(AudioInput::Cancel);
            }
            sess.evt_rx = None;
        }
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_uz_dusmuxamedov_sado_native_Native_pollEvents(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    let mut events: Vec<Value> = Vec::new();
    let mut finished = false;
    if let Ok(mut g) = state().lock() {
        if let Some(sess) = g.session.as_mut() {
            if let Some(rx) = sess.evt_rx.as_ref() {
                loop {
                    match rx.try_recv() {
                        Ok(SttEvent::Partial(text)) => {
                            events.push(json!({ "kind": "partial", "text": text }));
                        }
                        Ok(SttEvent::Final(text)) => {
                            events.push(json!({ "kind": "final", "text": text }));
                            finished = true;
                            break;
                        }
                        Ok(SttEvent::Cancelled) => {
                            events.push(json!({ "kind": "cancelled" }));
                            finished = true;
                            break;
                        }
                        Ok(SttEvent::Error(message)) => {
                            events.push(json!({ "kind": "error", "message": message }));
                            finished = true;
                            break;
                        }
                        Err(mpsc::TryRecvError::Empty) => break,
                        Err(mpsc::TryRecvError::Disconnected) => {
                            finished = true;
                            break;
                        }
                    }
                }
            } else {
                finished = true;
            }
            if finished {
                sess.audio_tx = None;
                sess.evt_rx = None;
            }
        }
        if finished {
            g.session = None;
        }
    }
    let json = serde_json::to_string(&events).unwrap_or_else(|_| "[]".to_string());
    to_jstring(&env, &json)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_uz_dusmuxamedov_sado_native_Native_finalizeText(
    mut env: JNIEnv,
    _class: JClass,
    raw: JString,
) -> jstring {
    let Some(raw) = jstr_to_string(&mut env, &raw) else {
        return to_jstring(&env, "");
    };
    let text = core_clone()
        .and_then(|c| c.finalize_text(&raw).ok())
        .unwrap_or_default();
    to_jstring(&env, &text)
}
