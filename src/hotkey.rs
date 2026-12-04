//! Global hotkeys (RegisterHotKey) on a dedicated "capture" thread that also
//! copies the selection, for the hotkey and for auto mode.

use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::app::{self, Origin};
use crate::win32::*;
use crate::{autoselect, capture};

/// Hotkey slots, also the ids passed to RegisterHotKey.
pub const SLOT_TRANSLATE: i32 = 1;
pub const SLOT_TOGGLE: i32 = 2;
pub const SLOT_OCR: i32 = 3;

const WM_SET_HOTKEY: u32 = WM_APP + 1;
/// wParam = delay in ms, lParam = autoselect::downs() at the gesture.
pub const WM_AUTO_CAPTURE: u32 = WM_APP + 2;
const CAPTURE_TIMEOUT: Duration = Duration::from_millis(1200);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hotkey {
    pub modifiers: u32,
    pub vk: u32,
    /// Normalized label, e.g. "Ctrl+Alt+T".
    pub text: String,
}

const MODIFIER_ORDER: [(u32, &str); 4] =
    [(MOD_CONTROL, "Ctrl"), (MOD_ALT, "Alt"), (MOD_SHIFT, "Shift"), (MOD_WIN, "Win")];

const NAMED_KEYS: [(&str, u32, &str); 21] = [
    ("space", 0x20, "Space"),
    ("ins", 0x2D, "Insert"),
    ("insert", 0x2D, "Insert"),
    ("del", 0x2E, "Delete"),
    ("delete", 0x2E, "Delete"),
    ("home", 0x24, "Home"),
    ("end", 0x23, "End"),
    ("pgup", 0x21, "PgUp"),
    ("pageup", 0x21, "PgUp"),
    ("pgdown", 0x22, "PgDown"),
    ("pagedown", 0x22, "PgDown"),
    ("pause", 0x13, "Pause"),
    ("scrolllock", 0x91, "ScrollLock"),
    ("print", 0x2C, "Print"),
    ("up", 0x26, "Up"),
    ("down", 0x28, "Down"),
    ("left", 0x25, "Left"),
    ("right", 0x27, "Right"),
    ("`", 0xC0, "`"),
    ("oem3", 0xC0, "`"),
    ("tilde", 0xC0, "`"),
];

fn modifier_flag(name: &str) -> Option<u32> {
    match name.to_ascii_lowercase().as_str() {
        "ctrl" | "control" => Some(MOD_CONTROL),
        "alt" => Some(MOD_ALT),
        "shift" => Some(MOD_SHIFT),
        "win" | "meta" => Some(MOD_WIN),
        _ => None,
    }
}

/// Parses "Alt+F1", "Ctrl+Shift+T", "Win+Q"... Errors are user-facing (Vietnamese).
pub fn parse_hotkey(text: &str) -> Result<Hotkey, String> {
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    if compact.is_empty() {
        return Err("Chưa chọn phím tắt.".into());
    }
    let parts: Vec<&str> = compact.split('+').collect();
    let (key, mod_names) = parts.split_last().expect("split never returns nothing");
    let mut modifiers = 0;
    for name in mod_names {
        modifiers |= modifier_flag(name).ok_or_else(|| format!("Phím bổ trợ không hợp lệ: {name}"))?;
    }
    if modifier_flag(key).is_some() {
        return Err("Phím tắt cần thêm một phím thường (ví dụ F1 hoặc T), không chỉ Ctrl/Alt/Shift/Win.".into());
    }
    let lower = key.to_ascii_lowercase();
    let (vk, label, is_function_key) = if let Some(n) = lower
        .strip_prefix('f')
        .and_then(|n| n.parse::<u32>().ok())
        .filter(|n| (1..=24).contains(n))
    {
        (0x70 + n - 1, format!("F{n}"), true)
    } else if key.chars().count() == 1 && key.chars().all(|c| c.is_ascii_alphanumeric()) {
        let c = key.to_ascii_uppercase();
        (c.chars().next().unwrap() as u32, c, false)
    } else if let Some((_, vk, name)) = NAMED_KEYS.iter().find(|(n, _, _)| *n == lower) {
        (*vk, name.to_string(), false)
    } else {
        return Err(format!("Phím '{key}' chưa được hỗ trợ làm phím tắt."));
    };
    if !is_function_key && modifiers & !MOD_SHIFT == 0 {
        return Err("Phím này cần đi kèm Ctrl, Alt hoặc Win, nếu không sẽ chặn việc gõ phím bình thường.".into());
    }
    let mut names: Vec<String> = MODIFIER_ORDER
        .iter()
        .filter(|(flag, _)| modifiers & flag != 0)
        .map(|(_, n)| n.to_string())
        .collect();
    names.push(label);
    Ok(Hotkey { modifiers, vk, text: names.join("+") })
}

/// Name of a virtual key as used in hotkey labels, if supported.
pub fn vk_name(vk: u32) -> Option<String> {
    match vk {
        0x70..=0x87 => Some(format!("F{}", vk - 0x70 + 1)),
        0x30..=0x39 | 0x41..=0x5A => char::from_u32(vk).map(String::from),
        _ => NAMED_KEYS.iter().find(|(_, v, _)| *v == vk).map(|(_, _, n)| n.to_string()),
    }
}

/// Value for the Windows hotkey control (HKM_SETHOTKEY). The control has no
/// Win modifier, so a Win+... hotkey shows without it.
pub fn to_control_value(hotkey: &Hotkey) -> usize {
    let mut flags = 0u8;
    if hotkey.modifiers & MOD_SHIFT != 0 {
        flags |= HOTKEYF_SHIFT;
    }
    if hotkey.modifiers & MOD_CONTROL != 0 {
        flags |= HOTKEYF_CONTROL;
    }
    if hotkey.modifiers & MOD_ALT != 0 {
        flags |= HOTKEYF_ALT;
    }
    if matches!(hotkey.vk, 0x21..=0x28 | 0x2D | 0x2E) {
        flags |= HOTKEYF_EXT; // navigation keys are "extended" keys
    }
    ((flags as usize) << 8) | (hotkey.vk as usize & 0xFF)
}

/// Hotkey from the control's value (HKM_GETHOTKEY); None if the box is empty.
pub fn from_control_value(value: usize) -> Option<Result<Hotkey, String>> {
    let vk = (value & 0xFF) as u32;
    let flags = ((value >> 8) & 0xFF) as u8;
    if vk == 0 {
        return None;
    }
    let mut parts = Vec::new();
    if flags & HOTKEYF_CONTROL != 0 {
        parts.push("Ctrl".to_string());
    }
    if flags & HOTKEYF_ALT != 0 {
        parts.push("Alt".to_string());
    }
    if flags & HOTKEYF_SHIFT != 0 {
        parts.push("Shift".to_string());
    }
    match vk_name(vk) {
        Some(name) => parts.push(name),
        None => return Some(Err("Phím này chưa được hỗ trợ làm phím tắt.".into())),
    }
    Some(parse_hotkey(&parts.join("+")))
}

pub struct HotkeyThread {
    thread_id: u32,
    handle: Option<JoinHandle<()>>,
    pending: Arc<Mutex<Option<Hotkey>>>,
    replies: Mutex<Receiver<bool>>,
}

impl HotkeyThread {
    pub fn start(restore_clipboard: Arc<AtomicBool>) -> Option<HotkeyThread> {
        let pending = Arc::new(Mutex::new(None::<Hotkey>));
        let (reply_tx, reply_rx) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::channel();
        let thread_pending = pending.clone();
        let handle = std::thread::Builder::new()
            .name("hotkey".into())
            .spawn(move || run(ready_tx, reply_tx, thread_pending, restore_clipboard))
            .ok()?;
        let thread_id = ready_rx.recv_timeout(Duration::from_secs(5)).ok()?;
        Some(HotkeyThread { thread_id, handle: Some(handle), pending, replies: Mutex::new(reply_rx) })
    }

    pub fn thread_id(&self) -> u32 {
        self.thread_id
    }

    /// Replaces the hotkey in `slot` (None = unregister). Returns success.
    pub fn set_hotkey(&self, slot: i32, hotkey: Option<&Hotkey>) -> bool {
        let replies = self.replies.lock().unwrap_or_else(|e| e.into_inner());
        while replies.try_recv().is_ok() {} // drop replies of timed-out calls
        *self.pending.lock().unwrap_or_else(|e| e.into_inner()) = hotkey.cloned();
        if unsafe { PostThreadMessageW(self.thread_id, WM_SET_HOTKEY, slot as usize, 0) } == 0 {
            return false;
        }
        replies.recv_timeout(Duration::from_secs(5)).unwrap_or(false)
    }

    pub fn stop(&mut self) {
        unsafe {
            PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0);
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn run(ready: Sender<u32>, reply: Sender<bool>, pending: Arc<Mutex<Option<Hotkey>>>, restore: Arc<AtomicBool>) {
    let hwnd = create_message_window();
    let mut msg: MSG = zeroed();
    unsafe {
        PeekMessageW(&mut msg, null_mut(), 0, 0, PM_NOREMOVE); // make sure the queue exists
    }
    let _ = ready.send(unsafe { GetCurrentThreadId() });
    let mut registered: Vec<i32> = Vec::new();
    let copy = |hwnd: HWND| capture::copy_selection(hwnd, restore.load(Ordering::Relaxed), CAPTURE_TIMEOUT);

    while unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) } > 0 {
        match msg.message {
            WM_SET_HOTKEY => {
                let hotkey = pending.lock().unwrap_or_else(|e| e.into_inner()).take();
                let ok = register(msg.wParam as i32, hotkey.as_ref(), &mut registered);
                let _ = reply.send(ok);
            }
            WM_HOTKEY if msg.wParam == SLOT_TRANSLATE as usize => {
                app::post_captured(copy(hwnd), Origin::Hotkey);
            }
            WM_HOTKEY if msg.wParam == SLOT_OCR as usize => {
                capture::mask_held_modifiers();
                app::post_message(app::WM_APP_START_OCR, 0, 0);
            }
            WM_HOTKEY if msg.wParam == SLOT_TOGGLE as usize => {
                // The user still holds e.g. Alt: keep its release from opening
                // the foreground app's menu bar.
                capture::mask_held_modifiers();
                app::post_message(app::WM_APP_TOGGLE_AUTO, 0, 0);
            }
            WM_AUTO_CAPTURE => {
                let token = msg.lParam as u64;
                if autoselect::downs() != token {
                    continue; // a newer click already happened
                }
                wait_pumping_sent(Duration::from_millis(msg.wParam as u64));
                if autoselect::downs() != token {
                    continue; // clicked again (e.g. triple click): wait for that one
                }
                if let Some(text) = copy(hwnd).filter(|t| !t.trim().is_empty()) {
                    app::post_captured(Some(text), Origin::Auto);
                }
            }
            _ => unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            },
        }
    }
    unsafe {
        for slot in registered {
            UnregisterHotKey(null_mut(), slot);
        }
        if !hwnd.is_null() {
            DestroyWindow(hwnd);
        }
    }
}

fn register(slot: i32, hotkey: Option<&Hotkey>, registered: &mut Vec<i32>) -> bool {
    unsafe {
        if let Some(pos) = registered.iter().position(|&s| s == slot) {
            UnregisterHotKey(null_mut(), slot);
            registered.remove(pos);
        }
        let Some(hotkey) = hotkey else {
            return true;
        };
        if RegisterHotKey(null_mut(), slot, hotkey.modifiers | MOD_NOREPEAT, hotkey.vk) == 0 {
            crate::log_warn!(
                "RegisterHotKey({}) failed, error {}",
                hotkey.text,
                std::io::Error::last_os_error().raw_os_error().unwrap_or(0)
            );
            return false;
        }
        registered.push(slot);
        crate::log_info!("Hotkey {} registered (slot {slot})", hotkey.text);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_alt_f1() {
        let hk = parse_hotkey("Alt+F1").unwrap();
        assert_eq!((hk.modifiers, hk.vk, hk.text.as_str()), (MOD_ALT, 0x70, "Alt+F1"));
    }

    #[test]
    fn normalizes_order_and_case() {
        let hk = parse_hotkey("shift+ctrl+t").unwrap();
        assert_eq!(hk.modifiers, MOD_CONTROL | MOD_SHIFT);
        assert_eq!(hk.vk, 'T' as u32);
        assert_eq!(hk.text, "Ctrl+Shift+T");
        assert_eq!(parse_hotkey("Meta+Q").unwrap().modifiers, MOD_WIN);
        assert_eq!(parse_hotkey("Ctrl+PgDown").unwrap().vk, 0x22);
        assert_eq!(parse_hotkey("F9").unwrap().modifiers, 0);
        assert_eq!(parse_hotkey("Alt+F12").unwrap().vk, 0x7B);
    }

    #[test]
    fn rejects_bad_hotkeys() {
        for text in ["", "A", "Shift+A", "Alt+Ctrl", "Hyper+F1", "Alt+F25", "Ctrl+Enter"] {
            assert!(parse_hotkey(text).is_err(), "{text}");
        }
    }

    #[test]
    fn control_value_round_trip() {
        for text in ["Alt+F1", "Alt+F12", "Ctrl+Shift+T", "Ctrl+Alt+PgDown", "F9"] {
            let hk = parse_hotkey(text).unwrap();
            let back = from_control_value(to_control_value(&hk)).unwrap().unwrap();
            assert_eq!(back, hk, "{text}");
        }
        assert!(from_control_value(0).is_none());
    }
}
