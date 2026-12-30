//! Windows tray agent: hidden Win32 window, Shell_NotifyIcon tray, global
//! hotkeys, cpal microphone capture, SendInput/clipboard insertion, and a
//! native layered floating pill. Settings/History/Dictionary open in a
//! separate `--settings` process so this process stays tiny while idle.

#![allow(unsafe_op_in_unsafe_fn)]

use crate::i18n::I18n;
use crate::paths;
use app_core::AppCore;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::collections::VecDeque;
use std::ffi::c_void;
use std::mem::size_of;
use std::ptr;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use stt_engine::{AudioInput, MonoResampler, SttEvent};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

// Numeric Win32 constants kept local so the FFI surface stays explicit.
const WM_CREATE: u32 = 0x0001;
const WM_DESTROY: u32 = 0x0002;
const WM_PAINT: u32 = 0x000F;
const WM_CLOSE: u32 = 0x0010;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_TIMER: u32 = 0x0113;
const WM_HOTKEY: u32 = 0x0312;
const WM_APP: u32 = 0x8000;
const WM_APP_TRAY: u32 = WM_APP + 1;
const WM_APP_EVENT: u32 = WM_APP + 2;
pub const WM_APP_RELOAD: u32 = WM_APP + 3;
const WM_APP_PILL_CANCEL: u32 = WM_APP + 4;
const WM_CONTEXTMENU: u32 = 0x007B;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_LBUTTONDBLCLK: u32 = 0x0203;
const WM_LBUTTONDOWN: u32 = 0x0201;

const WS_POPUP: u32 = 0x8000_0000;
const WS_EX_TOPMOST: u32 = 0x0000_0008;
const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
const WS_EX_LAYERED: u32 = 0x0008_0000;
const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
const LWA_ALPHA: u32 = 0x2;
const SW_HIDE: i32 = 0;
const SW_SHOWNA: i32 = 8;
const HWND_TOPMOST_RAW: HWND = -1isize;
const SWP_NOACTIVATE: u32 = 0x0010;
const SWP_SHOWWINDOW: u32 = 0x0040;
const CS_VREDRAW: u32 = 0x0001;
const CS_HREDRAW: u32 = 0x0002;

const MB_OK: u32 = 0;
const MB_ICONERROR: u32 = 0x10;
const MB_ICONWARNING: u32 = 0x30;
const MB_SETFOREGROUND: u32 = 0x10000;

const TPM_RIGHTBUTTON: u32 = 0x0002;
const TPM_RETURNCMD: u32 = 0x0100;
const MF_STRING: u32 = 0;
const MF_SEPARATOR: u32 = 0x800;

const DT_SINGLELINE: u32 = 0x20;
const DT_VCENTER: u32 = 0x4;
const DT_END_ELLIPSIS: u32 = 0x8000;
const DT_NOPREFIX: u32 = 0x800;
const SRCCOPY_RAW: ROP_CODE = 0x00CC_0020;

const MOD_ALT: u32 = 0x0001;
const MOD_CONTROL: u32 = 0x0002;
const MOD_SHIFT: u32 = 0x0004;
const MOD_WIN: u32 = 0x0008;
const VK_CONTROL: u32 = 0x11;
const VK_MENU: u32 = 0x12;
const VK_SHIFT: u32 = 0x10;
const VK_LWIN: u32 = 0x5B;
const VK_RETURN: u16 = 0x0D;
const VK_TAB: u16 = 0x09;
const VK_V: u16 = 0x56;
const INPUT_KEYBOARD_RAW: u32 = 1;
const KEYEVENTF_KEYUP_RAW: u32 = 0x0002;
const KEYEVENTF_UNICODE_RAW: u32 = 0x0004;

const TIMER_HOLD: usize = 1;
const TIMER_IDLE: usize = 2;
const TIMER_HIDE_PILL: usize = 3;
const TIMER_LEVEL: usize = 4;

const HOTKEY_HOLD_ID: i32 = 1;
const HOTKEY_TOGGLE_ID: i32 = 2;
const HOTKEY_CANCEL_ID: i32 = 3;
const HOTKEY_PASTE_ID: i32 = 4;

const MENU_TOGGLE: u32 = 1001;
const MENU_SETTINGS: u32 = 1002;
const MENU_HISTORY: u32 = 1003;
const MENU_DICTIONARY: u32 = 1004;
const MENU_PAUSE: u32 = 1005;
const MENU_PASTE: u32 = 1006;
const MENU_QUIT: u32 = 1007;

const TRAY_UID: u32 = 1;
const PILL_W: i32 = 520;
const PILL_H: i32 = 70;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn fill_wide(dst: &mut [u16], s: &str) {
    for v in dst.iter_mut() {
        *v = 0;
    }
    for (i, u) in s
        .encode_utf16()
        .take(dst.len().saturating_sub(1))
        .enumerate()
    {
        dst[i] = u;
    }
}

fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

fn truncate_chars(s: &str, max: usize) -> String {
    let cleaned: String = s
        .chars()
        .map(|c| {
            if c == '\n' || c == '\r' || c == '\t' {
                ' '
            } else {
                c
            }
        })
        .collect();
    let mut out = String::new();
    for (i, c) in cleaned.chars().enumerate() {
        if i >= max {
            out.push('…');
            break;
        }
        out.push(c);
    }
    out
}

fn msg_box(hwnd: HWND, title: &str, text: &str, flags: u32) {
    let t = wide(title);
    let m = wide(text);
    unsafe {
        MessageBoxW(hwnd, m.as_ptr(), t.as_ptr(), flags);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct HotkeySpec {
    mods: u32,
    vk: u32,
}

fn vk_from_name(key: &str) -> Option<u32> {
    let k = key.to_ascii_lowercase();
    let vk = match k.as_str() {
        "space" => 0x20,
        "tab" => 0x09,
        "enter" | "return" => 0x0D,
        "esc" | "escape" => 0x1B,
        "backspace" => 0x08,
        "delete" | "del" => 0x2E,
        "insert" | "ins" => 0x2D,
        "home" => 0x24,
        "end" => 0x23,
        "pageup" | "pgup" => 0x21,
        "pagedown" | "pgdn" => 0x22,
        "up" => 0x26,
        "down" => 0x28,
        "left" => 0x25,
        "right" => 0x27,
        "printscreen" | "prtsc" => 0x2C,
        "pause" => 0x13,
        "`" | "backtick" | "grave" => 0xC0,
        "-" => 0xBD,
        "=" => 0xBB,
        "[" => 0xDB,
        "]" => 0xDD,
        "\\" => 0xDC,
        ";" => 0xBA,
        "'" => 0xDE,
        "," => 0xBC,
        "." => 0xBE,
        "/" => 0xBF,
        other => {
            if other.len() == 1 {
                let c = other.chars().next()?.to_ascii_uppercase();
                if c.is_ascii_alphanumeric() {
                    c as u32
                } else {
                    return None;
                }
            } else {
                let num = other.strip_prefix('f')?;
                let n: u32 = num.parse().ok()?;
                if (1..=24).contains(&n) {
                    0x6F + n
                } else {
                    return None;
                }
            }
        }
    };
    Some(vk)
}

fn parse_hotkey(s: &str) -> Option<HotkeySpec> {
    let parts: Vec<&str> = s
        .split('+')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect();
    if parts.len() < 2 {
        return None;
    }
    let mut mods = 0u32;
    for p in &parts[..parts.len() - 1] {
        match p.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => mods |= MOD_CONTROL,
            "alt" => mods |= MOD_ALT,
            "shift" => mods |= MOD_SHIFT,
            "win" | "windows" | "super" | "meta" => mods |= MOD_WIN,
            _ => return None,
        }
    }
    if mods == 0 {
        return None;
    }
    let vk = vk_from_name(parts[parts.len() - 1])?;
    Some(HotkeySpec { mods, vk })
}

fn key_down(vk: u32) -> bool {
    unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

fn combo_down(hk: HotkeySpec) -> bool {
    if !key_down(hk.vk) {
        return false;
    }
    if hk.mods & MOD_CONTROL != 0 && !key_down(VK_CONTROL) {
        return false;
    }
    if hk.mods & MOD_ALT != 0 && !key_down(VK_MENU) {
        return false;
    }
    if hk.mods & MOD_SHIFT != 0 && !key_down(VK_SHIFT) {
        return false;
    }
    if hk.mods & MOD_WIN != 0 && !key_down(VK_LWIN) {
        return false;
    }
    true
}

// ---------------------------------------------------------------------------
// Global event queue posted from worker threads into the tray window
// ---------------------------------------------------------------------------

enum AppEvent {
    Stt { session: u64, event: SttEvent },
}

fn event_queue() -> &'static Mutex<VecDeque<AppEvent>> {
    static Q: OnceLock<Mutex<VecDeque<AppEvent>>> = OnceLock::new();
    Q.get_or_init(|| Mutex::new(VecDeque::new()))
}

fn post_event(hwnd: HWND, ev: AppEvent) {
    if let Ok(mut q) = event_queue().lock() {
        q.push_back(ev);
    }
    unsafe {
        PostMessageW(hwnd, WM_APP_EVENT, 0, 0);
    }
}

// ---------------------------------------------------------------------------
// Text insertion
// ---------------------------------------------------------------------------

fn key_input(vk: u16, scan: u16, flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD_RAW,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn send_inputs(inputs: &[INPUT]) -> Result<(), String> {
    if inputs.is_empty() {
        return Ok(());
    }
    let sent = unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            size_of::<INPUT>() as i32,
        )
    };
    if sent as usize == inputs.len() {
        Ok(())
    } else {
        Err(format!("SendInput injected {sent}/{} events", inputs.len()))
    }
}

fn send_unicode_text(text: &str) -> Result<(), String> {
    let mut inputs: Vec<INPUT> = Vec::new();
    for ch in text.chars() {
        if ch == '\r' {
            continue;
        }
        if ch == '\n' {
            inputs.push(key_input(VK_RETURN, 0, 0));
            inputs.push(key_input(VK_RETURN, 0, KEYEVENTF_KEYUP_RAW));
            continue;
        }
        if ch == '\t' {
            inputs.push(key_input(VK_TAB, 0, 0));
            inputs.push(key_input(VK_TAB, 0, KEYEVENTF_KEYUP_RAW));
            continue;
        }
        let mut units = [0u16; 2];
        for u in ch.encode_utf16(&mut units) {
            inputs.push(key_input(0, *u, KEYEVENTF_UNICODE_RAW));
            inputs.push(key_input(
                0,
                *u,
                KEYEVENTF_UNICODE_RAW | KEYEVENTF_KEYUP_RAW,
            ));
        }
    }
    send_inputs(&inputs)
}

fn send_ctrl_v() -> Result<(), String> {
    let inputs = [
        key_input(VK_CONTROL as u16, 0, 0),
        key_input(VK_V, 0, 0),
        key_input(VK_V, 0, KEYEVENTF_KEYUP_RAW),
        key_input(VK_CONTROL as u16, 0, KEYEVENTF_KEYUP_RAW),
    ];
    send_inputs(&inputs)
}

fn clipboard_insert(text: &str, restore_previous: bool) -> Result<(), String> {
    let mut clipboard = arboard::Clipboard::new().map_err(|e| format!("clipboard open: {e}"))?;
    let previous = if restore_previous {
        clipboard.get_text().ok()
    } else {
        None
    };
    clipboard
        .set_text(text.to_string())
        .map_err(|e| format!("clipboard set: {e}"))?;
    drop(clipboard);
    send_ctrl_v()?;
    if let Some(prev) = previous {
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(380));
            if let Ok(mut c) = arboard::Clipboard::new() {
                let _ = c.set_text(prev);
            }
        });
    }
    Ok(())
}

fn insert_text(text: &str, settings: &storage::Settings) -> Result<(), String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    match settings.insert_method.as_str() {
        "clipboard" => clipboard_insert(trimmed, settings.clipboard_fallback),
        "sendinput" => send_unicode_text(trimmed),
        _ => match send_unicode_text(trimmed) {
            Ok(()) => Ok(()),
            Err(e) => {
                if settings.clipboard_fallback {
                    clipboard_insert(trimmed, true)
                        .map_err(|e2| format!("{e}; clipboard fallback: {e2}"))
                } else {
                    Err(e)
                }
            }
        },
    }
}

// ---------------------------------------------------------------------------
// Microphone capture
// ---------------------------------------------------------------------------

fn build_stream<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    tx: Sender<AudioInput>,
    level: Arc<AtomicU32>,
    rate: u32,
    channels: usize,
    convert: fn(T) -> f32,
) -> Result<cpal::Stream, cpal::BuildStreamError>
where
    T: cpal::SizedSample + Send + 'static,
{
    let mut resampler = MonoResampler::new(rate, 16_000);
    let ch = channels.max(1);
    let error_callback = |e| {
        paths::log_line(&format!("audio stream error: {e}"));
    };
    device.build_input_stream(
        config,
        move |data: &[T], _info| {
            if data.is_empty() {
                return;
            }
            let mut mono: Vec<f32> = Vec::with_capacity((data.len() / ch).max(1));
            for frame in data.chunks(ch) {
                let sum: f32 = frame.iter().map(|s| convert(*s)).sum();
                mono.push(sum / frame.len().max(1) as f32);
            }
            let out = resampler.push(&mono);
            if !out.is_empty() {
                let rms = (out.iter().map(|v| v * v).sum::<f32>() / out.len() as f32).sqrt();
                level.store(rms.to_bits(), Ordering::Relaxed);
                let _ = tx.send(AudioInput::Samples(out));
            }
        },
        error_callback,
        None,
    )
}

fn start_audio_capture(
    tx: Sender<AudioInput>,
    level: Arc<AtomicU32>,
) -> Result<cpal::Stream, String> {
    let host = cpal::default_host();
    let device = host
        .default_input_device()
        .ok_or_else(|| "no microphone input device".to_string())?;
    let supported = device
        .default_input_config()
        .map_err(|e| format!("default input config: {e}"))?;
    let format = supported.sample_format();
    let config = supported.config();
    let rate = config.sample_rate.0;
    let channels = config.channels as usize;
    let stream = match format {
        cpal::SampleFormat::F32 => {
            build_stream::<f32>(&device, &config, tx, level, rate, channels, |s| s)
        }
        cpal::SampleFormat::I16 => {
            build_stream::<i16>(&device, &config, tx, level, rate, channels, |s| {
                s as f32 / 32768.0
            })
        }
        cpal::SampleFormat::U16 => {
            build_stream::<u16>(&device, &config, tx, level, rate, channels, |s| {
                (s as f32 - 32768.0) / 32768.0
            })
        }
        other => return Err(format!("unsupported input sample format: {other:?}")),
    }
    .map_err(|e| format!("input stream: {e}"))?;
    stream
        .play()
        .map_err(|e| format!("start audio stream: {e}"))?;
    Ok(stream)
}

// ---------------------------------------------------------------------------
// Floating pill
// ---------------------------------------------------------------------------

struct Pill {
    hwnd: HWND,
    tray_hwnd: HWND,
    label: String,
    text: String,
    level: Arc<AtomicU32>,
    font_small: HFONT,
    font_main: HFONT,
}

impl Drop for Pill {
    fn drop(&mut self) {
        if self.font_small != 0 {
            unsafe {
                DeleteObject(self.font_small);
            }
        }
        if self.font_main != 0 {
            unsafe {
                DeleteObject(self.font_main);
            }
        }
    }
}

impl Pill {
    fn new(tray_hwnd: HWND, hinst: HINSTANCE) -> Result<Box<Self>, String> {
        let face = wide("Segoe UI");
        let font_small =
            unsafe { CreateFontW(-12, 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr()) };
        let font_main =
            unsafe { CreateFontW(-16, 0, 0, 0, 500, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr()) };
        if font_small == 0 || font_main == 0 {
            return Err("CreateFontW failed".to_string());
        }
        let mut pill = Box::new(Self {
            hwnd: 0,
            tray_hwnd,
            label: String::new(),
            text: String::new(),
            level: Arc::new(AtomicU32::new(0f32.to_bits())),
            font_small,
            font_main,
        });
        let ptr = (&mut *pill as *mut Pill) as *const c_void;
        let class = wide("SadoPillWindow");
        let title = wide("Sado");
        let screen_w = unsafe { GetSystemMetrics(0) };
        let x = ((screen_w - PILL_W) / 2).max(0);
        let y = 32;
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_NOACTIVATE,
                class.as_ptr(),
                title.as_ptr(),
                WS_POPUP,
                x,
                y,
                PILL_W,
                PILL_H,
                0,
                0,
                hinst,
                ptr,
            )
        };
        if hwnd == 0 {
            return Err("CreateWindowExW(SadoPillWindow) failed".to_string());
        }
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr as isize);
            SetLayeredWindowAttributes(hwnd, 0, 240, LWA_ALPHA);
            let rgn = CreateRoundRectRgn(0, 0, PILL_W + 1, PILL_H + 1, 18, 18);
            if rgn != 0 {
                SetWindowRgn(hwnd, rgn, 1);
            }
            ShowWindow(hwnd, SW_HIDE);
        }
        pill.hwnd = hwnd;
        Ok(pill)
    }

    fn set(&mut self, label: &str, text: &str) {
        self.label = label.to_string();
        self.text = text.to_string();
        self.invalidate();
    }

    fn set_text(&mut self, text: &str) {
        self.text = text.to_string();
        self.invalidate();
    }

    fn invalidate(&self) {
        unsafe {
            InvalidateRect(self.hwnd, ptr::null(), 0);
        }
    }

    fn show(&self) {
        let screen_w = unsafe { GetSystemMetrics(0) };
        let x = ((screen_w - PILL_W) / 2).max(0);
        unsafe {
            ShowWindow(self.hwnd, SW_SHOWNA);
            SetWindowPos(
                self.hwnd,
                HWND_TOPMOST_RAW,
                x,
                32,
                PILL_W,
                PILL_H,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            InvalidateRect(self.hwnd, ptr::null(), 0);
        }
    }

    fn hide(&self) {
        unsafe {
            ShowWindow(self.hwnd, SW_HIDE);
        }
    }
}

fn draw_pill(hdc: HDC, pill: &Pill) {
    unsafe {
        let mut rc: RECT = std::mem::zeroed();
        if GetClientRect(pill.hwnd, &mut rc) == 0 {
            return;
        }
        let w = rc.right;
        let h = rc.bottom;
        let mem = CreateCompatibleDC(hdc);
        let bmp = CreateCompatibleBitmap(hdc, w, h);
        if mem == 0 || bmp == 0 {
            return;
        }
        let old = SelectObject(mem, bmp);

        let bg = CreateSolidBrush(rgb(13, 22, 32) as COLORREF);
        FillRect(mem, &rc, bg);
        DeleteObject(bg);

        let level = f32::from_bits(pill.level.load(Ordering::Relaxed)).clamp(0.0, 1.0);
        let accent = CreateSolidBrush(rgb(94, 234, 212) as COLORREF);
        let baseline = h / 2 + 16;
        let factors = [0.35f32, 0.7, 1.0, 0.65, 0.45];
        for (i, f) in factors.iter().enumerate() {
            let amp = (level * 26.0 * f).max(3.0) as i32;
            let bar = RECT {
                left: 20 + i as i32 * 6,
                top: baseline - amp,
                right: 23 + i as i32 * 6,
                bottom: baseline,
            };
            FillRect(mem, &bar, accent);
        }
        DeleteObject(accent);

        SetBkMode(mem, 1); // TRANSPARENT
        let label = wide(&pill.label);
        let label_rc = RECT {
            left: 58,
            top: 9,
            right: w - 14,
            bottom: 28,
        };
        let old_font = SelectObject(mem, pill.font_small);
        SetTextColor(mem, rgb(148, 197, 204) as COLORREF);
        DrawTextW(
            mem,
            label.as_ptr(),
            -1,
            &mut { label_rc },
            DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
        SelectObject(mem, pill.font_main);
        SetTextColor(mem, rgb(241, 245, 249) as COLORREF);
        let text = wide(&pill.text);
        let text_rc = RECT {
            left: 58,
            top: 29,
            right: w - 14,
            bottom: h - 8,
        };
        DrawTextW(
            mem,
            text.as_ptr(),
            -1,
            &mut { text_rc },
            DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
        SelectObject(mem, old_font);

        BitBlt(hdc, 0, 0, w, h, mem, 0, 0, SRCCOPY_RAW);
        SelectObject(mem, old);
        DeleteObject(bmp);
        DeleteDC(mem);
    }
}

unsafe extern "system" fn pill_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Pill;
            if !ptr.is_null() {
                draw_pill(hdc, &*ptr);
            }
            EndPaint(hwnd, &ps);
            0
        }
        WM_ERASEBKGND => 1,
        WM_LBUTTONDOWN => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Pill;
            if !ptr.is_null() {
                PostMessageW((*ptr).tray_hwnd, WM_APP_PILL_CANCEL, 0, 0);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn register_pill_class(hinst: HINSTANCE) {
    let class = wide("SadoPillWindow");
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(pill_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinst,
        hIcon: 0,
        hCursor: unsafe { LoadCursorW(0, std::ptr::without_provenance::<u16>(32512)) },
        hbrBackground: 0,
        lpszMenuName: ptr::null(),
        lpszClassName: class.as_ptr(),
        hIconSm: 0,
    };
    unsafe {
        RegisterClassExW(&wc);
    }
}

// ---------------------------------------------------------------------------
// Tray state
// ---------------------------------------------------------------------------

struct ActiveRecording {
    tx: Sender<AudioInput>,
    stream: cpal::Stream,
    hold_key: Option<HotkeySpec>,
}

struct TrayState {
    app: AppCore,
    hinst: HINSTANCE,
    hwnd: HWND,
    settings: storage::Settings,
    i18n: I18n,
    pill: Option<Box<Pill>>,
    tray_added: bool,
    tray_icon: HICON,
    hotkey_hold: Option<HotkeySpec>,
    hotkey_toggle: Option<HotkeySpec>,
    hotkey_cancel: Option<HotkeySpec>,
    hotkey_paste: Option<HotkeySpec>,
    hotkeys_active: bool,
    recording: Option<ActiveRecording>,
    active_session: Option<u64>,
    session_seq: u64,
    last_text: Option<String>,
    last_activity: Instant,
}

impl TrayState {
    fn new(app: AppCore, hinst: HINSTANCE) -> Box<Self> {
        let settings = app.settings().unwrap_or_default();
        let i18n = I18n::new(&settings.ui_language);
        Box::new(Self {
            app,
            hinst,
            hwnd: 0,
            settings,
            i18n,
            pill: None,
            tray_added: false,
            tray_icon: 0,
            hotkey_hold: None,
            hotkey_toggle: None,
            hotkey_cancel: None,
            hotkey_paste: None,
            hotkeys_active: false,
            recording: None,
            active_session: None,
            session_seq: 0,
            last_text: None,
            last_activity: Instant::now(),
        })
    }

    fn on_create(&mut self, hwnd: HWND) {
        self.hwnd = hwnd;
        self.tray_icon = unsafe {
            let icon = LoadIconW(self.hinst, std::ptr::without_provenance::<u16>(1));
            if icon != 0 {
                icon
            } else {
                LoadIconW(0, std::ptr::without_provenance::<u16>(32512))
            }
        };
        self.tray_add();
        self.register_hotkeys();
        unsafe {
            SetTimer(hwnd, TIMER_IDLE, 30_000, None);
        }
        paths::log_line("tray started");
        // Defer secondary startup work until after the tray is usable.
        match Pill::new(hwnd, self.hinst) {
            Ok(p) => self.pill = Some(p),
            Err(e) => paths::log_line(&format!("pill create failed: {e}")),
        }
        self.apply_autostart();
    }

    fn tray_add(&mut self) {
        let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = self.hwnd;
        nid.uID = TRAY_UID;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_APP_TRAY;
        nid.hIcon = self.tray_icon;
        fill_wide(&mut nid.szTip, &self.i18n.t("tray_tooltip"));
        let ok = unsafe { Shell_NotifyIconW(NIM_ADD, &nid) };
        self.tray_added = ok != 0;
    }

    fn tray_update_tip(&self) {
        if !self.tray_added {
            return;
        }
        let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = self.hwnd;
        nid.uID = TRAY_UID;
        nid.uFlags = NIF_TIP;
        fill_wide(&mut nid.szTip, &self.i18n.t("tray_tooltip"));
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    fn tray_remove(&mut self) {
        if !self.tray_added {
            return;
        }
        let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = self.hwnd;
        nid.uID = TRAY_UID;
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &nid);
        }
        self.tray_added = false;
    }

    fn unregister_hotkeys(&mut self) {
        if self.hotkeys_active {
            for id in [
                HOTKEY_HOLD_ID,
                HOTKEY_TOGGLE_ID,
                HOTKEY_CANCEL_ID,
                HOTKEY_PASTE_ID,
            ] {
                unsafe {
                    UnregisterHotKey(self.hwnd, id);
                }
            }
            self.hotkeys_active = false;
        }
    }

    fn register_hotkeys(&mut self) {
        self.unregister_hotkeys();
        self.hotkey_hold = parse_hotkey(&self.settings.hotkey_hold);
        self.hotkey_toggle = parse_hotkey(&self.settings.hotkey_toggle);
        self.hotkey_cancel = parse_hotkey(&self.settings.hotkey_cancel);
        self.hotkey_paste = parse_hotkey(&self.settings.hotkey_paste_last);
        if self.settings.hotkeys_paused {
            return;
        }
        self.hotkeys_active = true;
        let mut failed = Vec::new();
        for (id, hk) in [
            (HOTKEY_HOLD_ID, self.hotkey_hold),
            (HOTKEY_TOGGLE_ID, self.hotkey_toggle),
            (HOTKEY_CANCEL_ID, self.hotkey_cancel),
            (HOTKEY_PASTE_ID, self.hotkey_paste),
        ] {
            if let Some(spec) = hk {
                let ok = unsafe { RegisterHotKey(self.hwnd, id, spec.mods, spec.vk) };
                if ok == 0 {
                    failed.push((id, spec));
                }
            }
        }
        if !failed.is_empty() {
            paths::log_line(&format!("hotkey registration failed: {failed:?}"));
        }
    }

    fn apply_autostart(&self) {
        let enabled = self.settings.launch_on_login;
        let subkey = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
        let value = wide("Sado");
        let mut key: HKEY = 0;
        let res = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                KEY_SET_VALUE,
                &mut key,
            )
        };
        if res != 0 {
            paths::log_line(&format!("RegOpenKeyExW(Run) failed: {res}"));
            return;
        }
        if enabled {
            if let Ok(exe) = std::env::current_exe() {
                let quoted = format!("\"{}\"", exe.display());
                let data = wide(&quoted);
                let bytes = unsafe {
                    std::slice::from_raw_parts(data.as_ptr() as *const u8, data.len() * 2)
                };
                let r = unsafe {
                    RegSetValueExW(
                        key,
                        value.as_ptr(),
                        0,
                        REG_SZ,
                        bytes.as_ptr(),
                        bytes.len() as u32,
                    )
                };
                if r != 0 {
                    paths::log_line(&format!("RegSetValueExW failed: {r}"));
                }
            }
        } else {
            unsafe {
                RegDeleteValueW(key, value.as_ptr());
            }
        }
        unsafe {
            RegCloseKey(key);
        }
    }

    fn reload_settings(&mut self) {
        match self.app.settings() {
            Ok(s) => {
                self.settings = s;
                self.i18n.set_lang(&self.settings.ui_language);
                self.register_hotkeys();
                self.apply_autostart();
                self.tray_update_tip();
            }
            Err(e) => paths::log_line(&format!("reload settings failed: {e}")),
        }
    }

    fn show_error(&self, text: &str) {
        paths::log_line(text);
        let title = self.i18n.t("notify_error_title");
        msg_box(
            self.hwnd,
            &title,
            text,
            MB_OK | MB_ICONERROR | MB_SETFOREGROUND,
        );
    }

    fn open_settings(&self, tab: &str) {
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe)
                .arg(format!("--settings={tab}"))
                .spawn();
        }
    }

    fn toggle_recording(&mut self) {
        if self.recording.is_some() {
            self.stop_recording();
        } else if self.active_session.is_none() {
            self.start_recording(None);
        }
    }

    fn start_recording(&mut self, hold_spec: Option<HotkeySpec>) {
        if self.recording.is_some() || self.active_session.is_some() {
            return;
        }
        if !self.app.models_ready() {
            let title = self.i18n.t("notify_model_missing_title");
            let text = self.i18n.t("notify_model_missing_text");
            msg_box(self.hwnd, &title, &text, MB_OK | MB_ICONWARNING);
            self.open_settings("models");
            return;
        }
        if let Some(pill) = self.pill.as_mut() {
            pill.set(&self.i18n.t("pill_loading"), "");
            pill.show();
        }
        if let Err(e) = self.app.load_models() {
            if let Some(pill) = self.pill.as_ref() {
                pill.hide();
            }
            let msg = format!("{}: {e}", self.i18n.t("error"));
            self.show_error(&msg);
            return;
        }
        let (audio_tx, audio_rx) = mpsc::channel::<AudioInput>();
        let (evt_tx, evt_rx) = mpsc::channel::<SttEvent>();
        self.session_seq = self.session_seq.wrapping_add(1);
        let sid = self.session_seq;
        if let Err(e) = self.app.spawn_dictation(audio_rx, evt_tx) {
            if let Some(pill) = self.pill.as_ref() {
                pill.hide();
            }
            let msg = format!("{}: {e}", self.i18n.t("error"));
            self.show_error(&msg);
            return;
        }
        let hwnd = self.hwnd;
        std::thread::spawn(move || {
            while let Ok(event) = evt_rx.recv() {
                post_event(
                    hwnd,
                    AppEvent::Stt {
                        session: sid,
                        event,
                    },
                );
            }
        });
        let level = Arc::new(AtomicU32::new(0f32.to_bits()));
        match start_audio_capture(audio_tx.clone(), level.clone()) {
            Ok(stream) => {
                self.active_session = Some(sid);
                self.recording = Some(ActiveRecording {
                    tx: audio_tx,
                    stream,
                    hold_key: hold_spec,
                });
                self.last_activity = Instant::now();
                if let Some(pill) = self.pill.as_mut() {
                    pill.level = level;
                    pill.set(&self.i18n.t("pill_listening"), "");
                    pill.show();
                }
                unsafe {
                    SetTimer(self.hwnd, TIMER_LEVEL, 80, None);
                    if hold_spec.is_some() {
                        SetTimer(self.hwnd, TIMER_HOLD, 30, None);
                    }
                }
            }
            Err(e) => {
                let _ = audio_tx.send(AudioInput::Cancel);
                self.active_session = None;
                if let Some(pill) = self.pill.as_ref() {
                    pill.hide();
                }
                self.show_error(&e);
            }
        }
    }

    fn stop_recording(&mut self) {
        if let Some(rec) = self.recording.take() {
            unsafe {
                KillTimer(self.hwnd, TIMER_HOLD);
                KillTimer(self.hwnd, TIMER_LEVEL);
            }
            let ActiveRecording { tx, stream, .. } = rec;
            drop(stream);
            let _ = tx.send(AudioInput::Stop);
            if self.active_session.is_some() {
                if let Some(pill) = self.pill.as_mut() {
                    pill.set(&self.i18n.t("pill_processing"), "");
                    pill.show();
                }
            }
        }
    }

    fn cancel_recording(&mut self) {
        if let Some(rec) = self.recording.take() {
            unsafe {
                KillTimer(self.hwnd, TIMER_HOLD);
                KillTimer(self.hwnd, TIMER_LEVEL);
            }
            let ActiveRecording { tx, stream, .. } = rec;
            drop(stream);
            let _ = tx.send(AudioInput::Cancel);
        }
        self.active_session = None;
        if let Some(pill) = self.pill.as_ref() {
            pill.hide();
        }
    }

    fn hide_pill(&self) {
        if let Some(pill) = self.pill.as_ref() {
            pill.hide();
        }
    }

    fn on_hotkey(&mut self, id: i32) {
        match id {
            HOTKEY_HOLD_ID => {
                if let Some(rec) = self.recording.as_ref() {
                    if rec.hold_key.is_some() {
                        self.stop_recording();
                    }
                } else if self.active_session.is_none() {
                    self.start_recording(self.hotkey_hold);
                }
            }
            HOTKEY_TOGGLE_ID => self.toggle_recording(),
            HOTKEY_CANCEL_ID => self.cancel_recording(),
            HOTKEY_PASTE_ID => self.paste_last(),
            _ => {}
        }
    }

    fn paste_last(&mut self) {
        if let Some(text) = self.last_text.clone() {
            if let Err(e) = insert_text(&text, &self.settings) {
                self.show_error(&e);
            }
        }
    }

    fn on_event(&mut self, session: u64, event: SttEvent) {
        if self.active_session != Some(session) {
            return;
        }
        match event {
            SttEvent::Partial(text) => {
                if let Some(pill) = self.pill.as_mut() {
                    pill.set_text(&truncate_chars(&text, 150));
                }
            }
            SttEvent::Final(raw) => {
                self.active_session = None;
                self.last_activity = Instant::now();
                match self.app.finalize_text(&raw) {
                    Ok(text) => {
                        if text.trim().is_empty() {
                            self.hide_pill();
                            return;
                        }
                        match insert_text(&text, &self.settings) {
                            Ok(()) => {
                                self.last_text = Some(text.clone());
                                if let Some(pill) = self.pill.as_mut() {
                                    pill.set(
                                        &self.i18n.t("pill_copied"),
                                        &truncate_chars(&text, 80),
                                    );
                                    pill.show();
                                }
                                unsafe {
                                    SetTimer(self.hwnd, TIMER_HIDE_PILL, 1800, None);
                                }
                            }
                            Err(e) => {
                                self.hide_pill();
                                let msg = format!("{}: {e}", self.i18n.t("error"));
                                self.show_error(&msg);
                            }
                        }
                    }
                    Err(e) => {
                        self.hide_pill();
                        let msg = format!("{}: {e}", self.i18n.t("error"));
                        self.show_error(&msg);
                    }
                }
            }
            SttEvent::Cancelled => {
                self.active_session = None;
                self.last_activity = Instant::now();
                self.hide_pill();
            }
            SttEvent::Error(e) => {
                self.active_session = None;
                self.last_activity = Instant::now();
                self.hide_pill();
                let msg = format!("{}: {e}", self.i18n.t("error"));
                self.show_error(&msg);
            }
        }
    }

    fn on_timer(&mut self, id: usize) {
        match id {
            TIMER_HOLD => {
                let should_stop = match self.recording.as_ref() {
                    Some(rec) => rec.hold_key.is_some_and(|hk| !combo_down(hk)),
                    None => {
                        unsafe {
                            KillTimer(self.hwnd, TIMER_HOLD);
                        }
                        false
                    }
                };
                if should_stop {
                    self.stop_recording();
                }
            }
            TIMER_IDLE => {
                if self.recording.is_none()
                    && self.active_session.is_none()
                    && self.app.is_model_loaded()
                {
                    let secs = self.settings.idle_unload_secs;
                    if secs > 0 && self.last_activity.elapsed() >= Duration::from_secs(secs) {
                        self.app.unload_models();
                        paths::log_line("models unloaded after idle timeout");
                    }
                }
            }
            TIMER_HIDE_PILL => {
                unsafe {
                    KillTimer(self.hwnd, TIMER_HIDE_PILL);
                }
                if self.active_session.is_none() {
                    self.hide_pill();
                }
            }
            TIMER_LEVEL => {
                if self.recording.is_some() {
                    if let Some(pill) = self.pill.as_ref() {
                        pill.invalidate();
                    }
                } else {
                    unsafe {
                        KillTimer(self.hwnd, TIMER_LEVEL);
                    }
                }
            }
            _ => {}
        }
    }

    fn show_menu(&mut self) {
        let menu = unsafe { CreatePopupMenu() };
        if menu == 0 {
            return;
        }
        let add = |id: u32, key: &str| {
            let text = wide(&self.i18n.t(key));
            unsafe {
                AppendMenuW(menu, MF_STRING, id as usize, text.as_ptr());
            }
        };
        add(MENU_TOGGLE, "tray_toggle");
        add(MENU_SETTINGS, "tray_settings");
        add(MENU_HISTORY, "tray_history");
        add(MENU_DICTIONARY, "tray_dictionary");
        unsafe {
            AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        }
        if self.settings.hotkeys_paused {
            add(MENU_PAUSE, "tray_resume_hotkey");
        } else {
            add(MENU_PAUSE, "tray_pause_hotkey");
        }
        add(MENU_PASTE, "tray_paste_last");
        unsafe {
            AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        }
        add(MENU_QUIT, "tray_quit");
        let mut pt = POINT { x: 0, y: 0 };
        unsafe {
            GetCursorPos(&mut pt);
            SetForegroundWindow(self.hwnd);
            let cmd = TrackPopupMenuEx(
                menu,
                TPM_RIGHTBUTTON | TPM_RETURNCMD,
                pt.x,
                pt.y,
                self.hwnd,
                ptr::null(),
            );
            PostMessageW(self.hwnd, 0, 0, 0);
            DestroyMenu(menu);
            if cmd != 0 {
                self.handle_menu(cmd as u32);
            }
        }
    }

    fn handle_menu(&mut self, id: u32) {
        match id {
            MENU_TOGGLE => self.toggle_recording(),
            MENU_SETTINGS => self.open_settings("home"),
            MENU_HISTORY => self.open_settings("history"),
            MENU_DICTIONARY => self.open_settings("dictionary"),
            MENU_PAUSE => {
                self.settings.hotkeys_paused = !self.settings.hotkeys_paused;
                let _ = self.app.save_settings(&self.settings);
                self.register_hotkeys();
            }
            MENU_PASTE => self.paste_last(),
            MENU_QUIT => unsafe {
                PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
            },
            _ => {}
        }
    }

    fn handle_message(&mut self, hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        match msg {
            WM_HOTKEY => {
                self.on_hotkey(wparam as i32);
                0
            }
            WM_TIMER => {
                self.on_timer(wparam);
                0
            }
            WM_APP_TRAY => {
                let event = (lparam as u32) & 0xFFFF;
                match event {
                    WM_CONTEXTMENU | WM_RBUTTONUP => self.show_menu(),
                    WM_LBUTTONDBLCLK => self.toggle_recording(),
                    _ => {}
                }
                0
            }
            WM_APP_EVENT => {
                loop {
                    let ev = event_queue().lock().ok().and_then(|mut q| q.pop_front());
                    match ev {
                        Some(AppEvent::Stt { session, event }) => self.on_event(session, event),
                        None => break,
                    }
                }
                0
            }
            WM_APP_RELOAD => {
                self.reload_settings();
                0
            }
            WM_APP_PILL_CANCEL => {
                self.cancel_recording();
                0
            }
            WM_CLOSE => {
                unsafe {
                    DestroyWindow(hwnd);
                }
                0
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    fn on_destroy(&mut self) {
        unsafe {
            KillTimer(self.hwnd, TIMER_IDLE);
            KillTimer(self.hwnd, TIMER_HIDE_PILL);
            KillTimer(self.hwnd, TIMER_HOLD);
            KillTimer(self.hwnd, TIMER_LEVEL);
        }
        if let Some(rec) = self.recording.take() {
            let ActiveRecording { tx, stream, .. } = rec;
            drop(stream);
            let _ = tx.send(AudioInput::Cancel);
        }
        self.active_session = None;
        self.unregister_hotkeys();
        self.tray_remove();
        if let Some(pill) = self.pill.take() {
            unsafe {
                DestroyWindow(pill.hwnd);
            }
            drop(pill);
        }
        paths::log_line("tray stopped");
    }
}

fn register_tray_class(hinst: HINSTANCE) {
    let class = wide("SadoTrayWindow");
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: 0,
        lpfnWndProc: Some(tray_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinst,
        hIcon: 0,
        hCursor: 0,
        hbrBackground: 0,
        lpszMenuName: ptr::null(),
        lpszClassName: class.as_ptr(),
        hIconSm: 0,
    };
    unsafe {
        RegisterClassExW(&wc);
    }
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            let cs = lparam as *const CREATESTRUCTW;
            if cs.is_null() {
                return 0;
            }
            let ptr = (*cs).lpCreateParams as *mut TrayState;
            if ptr.is_null() {
                return -1;
            }
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr as isize);
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                (*ptr).on_create(hwnd);
            }));
            if r.is_err() {
                paths::log_line("panic during tray create");
                return -1;
            }
            0
        }
        WM_DESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TrayState;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            if !ptr.is_null() {
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let mut state = Box::from_raw(ptr);
                    state.on_destroy();
                }));
                if r.is_err() {
                    paths::log_line("panic during tray destroy");
                }
            }
            PostQuitMessage(0);
            0
        }
        _ => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TrayState;
            if ptr.is_null() {
                return DefWindowProcW(hwnd, msg, wparam, lparam);
            }
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                (*ptr).handle_message(hwnd, msg, wparam, lparam)
            }));
            match r {
                Ok(v) => v,
                Err(_) => {
                    paths::log_line("panic in tray window procedure");
                    0
                }
            }
        }
    }
}

/// Runs the tray agent until the user quits.
pub fn run_tray() -> Result<(), String> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let hinst = unsafe { GetModuleHandleW(ptr::null()) };
    if hinst == 0 {
        return Err("GetModuleHandleW failed".to_string());
    }

    // Single instance per user session.
    let mutex_name = wide("Local\\SadoTraySingleton");
    let mutex = unsafe { CreateMutexW(ptr::null(), 0, mutex_name.as_ptr()) };
    if mutex == 0 {
        return Err("CreateMutexW failed".to_string());
    }
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        unsafe {
            CloseHandle(mutex);
        }
        return Ok(());
    }

    register_tray_class(hinst);
    register_pill_class(hinst);

    let p = paths::app_paths();
    let app = AppCore::open(&p.models_dir, &p.db_path, 4, false).map_err(|e| e.to_string())?;
    let state = TrayState::new(app, hinst);
    let state_ptr = Box::into_raw(state);
    let class = wide("SadoTrayWindow");
    let title = wide("Sado");
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            hinst,
            state_ptr as *const c_void,
        )
    };
    if hwnd == 0 {
        unsafe {
            let _ = Box::from_raw(state_ptr);
            CloseHandle(mutex);
        }
        return Err("CreateWindowExW(SadoTrayWindow) failed".to_string());
    }

    let mut msg: MSG = unsafe { std::mem::zeroed() };
    loop {
        let ret = unsafe { GetMessageW(&mut msg, 0, 0, 0) };
        if ret == 0 || ret == -1 {
            break;
        }
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    unsafe {
        CloseHandle(mutex);
    }
    Ok(())
}
