//! Gets the text selected in whatever app has focus, by sending it Ctrl+C.

use std::time::{Duration, Instant};

use crate::clipboard;
use crate::win32::*;

const MODIFIERS: [u16; 8] = [
    VK_LMENU, VK_RMENU, VK_LCONTROL, VK_RCONTROL, VK_LSHIFT, VK_RSHIFT, VK_LWIN, VK_RWIN,
];

/// Key-up events for modifiers the user still holds (from the hotkey).
/// Without this, Ctrl+C sent while Alt is held arrives as Ctrl+Alt+C. The mask
/// key first keeps the app from treating the Alt release as "open the menu".
fn release_modifiers() -> Vec<INPUT> {
    let held: Vec<u16> = MODIFIERS.into_iter().filter(|&vk| is_key_down(vk)).collect();
    if held.is_empty() {
        return Vec::new();
    }
    let mut inputs = vec![key_input(VK_MASK, false), key_input(VK_MASK, true)];
    inputs.extend(held.into_iter().map(|vk| key_input(vk, true)));
    inputs
}

/// Taps the mask key if Alt/Win is held, so their later release does not open
/// the foreground app's menu bar or the Start menu.
pub fn mask_held_modifiers() {
    if [VK_MENU, VK_LWIN, VK_RWIN].into_iter().any(is_key_down) {
        send_inputs(&[key_input(VK_MASK, false), key_input(VK_MASK, true)]);
    }
}

/// The selected text of the foreground app, or None.
///
/// Must run off the UI thread (when our own window has focus, the UI thread
/// has to process the Ctrl+C meanwhile). `hwnd` is a window owned by the
/// calling thread, used as clipboard owner.
pub fn copy_selection(hwnd: HWND, restore: bool, timeout: Duration) -> Option<String> {
    let backup = if restore { clipboard::snapshot(hwnd) } else { None };
    let sequence = unsafe { GetClipboardSequenceNumber() };

    let mut inputs = release_modifiers();
    inputs.extend([
        key_input(VK_LCONTROL, false),
        key_input(VK_C, false),
        key_input(VK_C, true),
        key_input(VK_LCONTROL, true),
    ]);
    send_inputs(&inputs);

    let deadline = Instant::now() + timeout;
    while unsafe { GetClipboardSequenceNumber() } == sequence {
        if Instant::now() > deadline {
            // Nothing selected, the app ignores Ctrl+C, or it runs as admin
            // (Windows blocks our keystrokes to elevated apps).
            crate::log_info!(
                "No clipboard change after Ctrl+C (foreground: {})",
                describe_window(unsafe { GetForegroundWindow() })
            );
            return None;
        }
        // Not a plain sleep: the copying app may be waiting for our window
        // (the clipboard owner since our last restore) to answer.
        wait_pumping_sent(Duration::from_millis(10));
    }
    wait_pumping_sent(Duration::from_millis(30)); // let the app finish writing all formats

    let text = match clipboard::read_text(hwnd) {
        Ok(text) => text,
        Err(_) => {
            crate::log_warn!("Clipboard busy while reading the copied text");
            None
        }
    };
    if let Some(items) = &backup {
        clipboard::restore(hwnd, items);
    }
    crate::log_info!(
        "Captured {} chars (foreground: {})",
        text.as_ref().map_or(0, |t| t.chars().count()),
        describe_window(unsafe { GetForegroundWindow() })
    );
    text
}
