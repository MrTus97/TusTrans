//! Auto mode: while it is on, selecting text with the mouse translates it at
//! once. Switched on/off with its own hotkey (Alt+F12 by default) or the tray.
//!
//! Gestures that count as a selection: a drag, a double/triple click, or a
//! Shift+click. To avoid firing on window drags, scrollbars, file drags or
//! links, the gesture must start over a cursor that is not one of Windows'
//! standard non-text cursors (arrow, hand, resize...): the text I-beam and
//! app-specific cursors (e.g. Excel's cell cross) are accepted. Clicks on our
//! own windows (the popup) are ignored.
//!
//! The low-level mouse hook runs on its own thread that does nothing else:
//! Windows routes every mouse event of the system through it, so if it were
//! busy (e.g. waiting for the clipboard) the whole mouse would lag.

use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::Duration;

use crate::app;
use crate::hotkey::WM_AUTO_CAPTURE;
use crate::win32::*;

pub const DRAG_THRESHOLD_PX: i32 = 6;
/// Wait after the button is released before copying: lets the app finish the
/// selection; after a double click, also leaves room for a triple click.
pub const DRAG_DELAY_MS: u32 = 60;
pub const MULTI_CLICK_DELAY_MS: u32 = 250;

/// Standard cursors that mean "not over selectable text".
const NON_TEXT_CURSOR_IDS: [u16; 15] = [
    32512, // IDC_ARROW
    32514, // IDC_WAIT
    32515, // IDC_CROSS
    32516, // IDC_UPARROW
    32642, 32643, 32644, 32645, // IDC_SIZENWSE, SIZENESW, SIZEWE, SIZENS
    32646, // IDC_SIZEALL
    32648, // IDC_NO
    32649, // IDC_HAND (links)
    32650, // IDC_APPSTARTING
    32651, // IDC_HELP
    32671, // IDC_PIN
    32672, // IDC_PERSON
];

/// Number of left-button presses seen so far. A capture request carries the
/// value at its gesture; a different value later means the user clicked again.
static DOWNS: AtomicU64 = AtomicU64::new(0);

pub fn downs() -> u64 {
    DOWNS.load(Ordering::SeqCst)
}

/// Pure gesture logic (no Win32 calls), so it can be unit-tested.
pub struct Gesture {
    down_pos: (i32, i32),
    last_down_time: u32,
    multi_click: bool,
    down_ok: bool,
    pub dbl_time: u32,
    pub dbl_cx: i32,
    pub dbl_cy: i32,
}

impl Gesture {
    pub fn new() -> Gesture {
        Gesture {
            down_pos: (i32::MIN / 2, i32::MIN / 2),
            last_down_time: 0,
            multi_click: false,
            down_ok: false,
            dbl_time: 500,
            dbl_cx: 4,
            dbl_cy: 4,
        }
    }

    /// Button pressed. Returns true when the click is outside our windows.
    pub fn on_down(&mut self, x: i32, y: i32, time_ms: u32, own_window: bool, text_cursor: bool) -> bool {
        let elapsed = time_ms.wrapping_sub(self.last_down_time);
        let (px, py) = self.down_pos;
        self.multi_click =
            elapsed <= self.dbl_time && (x - px).abs() <= self.dbl_cx && (y - py).abs() <= self.dbl_cy;
        self.last_down_time = time_ms;
        self.down_pos = (x, y);
        self.down_ok = !own_window && text_cursor;
        !own_window
    }

    /// Button released. Returns the delay before copying if it was a selection.
    pub fn on_up(&self, x: i32, y: i32, shift_held: bool) -> Option<u32> {
        if !self.down_ok {
            return None;
        }
        let (dx, dy) = (x - self.down_pos.0, y - self.down_pos.1);
        let dragged = dx * dx + dy * dy >= DRAG_THRESHOLD_PX * DRAG_THRESHOLD_PX;
        let shift_click = !dragged && !self.multi_click && shift_held;
        if !(dragged || self.multi_click || shift_click) {
            return None; // a plain click
        }
        Some(if self.multi_click { MULTI_CLICK_DELAY_MS } else { DRAG_DELAY_MS })
    }
}

struct HookContext {
    gesture: Gesture,
    own_pid: u32,
    non_text_cursors: Vec<HCURSOR>,
    capture_thread: u32,
}

thread_local! {
    static CONTEXT: RefCell<Option<HookContext>> = const { RefCell::new(None) };
}

impl HookContext {
    fn is_own_window(&self, pt: POINT) -> bool {
        unsafe {
            let hwnd = WindowFromPoint(pt);
            if hwnd.is_null() {
                return false;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            pid == self.own_pid
        }
    }

    fn text_cursor(&self) -> bool {
        let mut info: CURSORINFO = zeroed();
        info.cbSize = std::mem::size_of::<CURSORINFO>() as u32;
        if unsafe { GetCursorInfo(&mut info) } == 0 || info.hCursor.is_null() {
            return true; // unknown or hidden cursor: don't block
        }
        !self.non_text_cursors.contains(&info.hCursor)
    }

    fn handle(&mut self, message: u32, info: &MSLLHOOKSTRUCT) {
        if message == WM_LBUTTONDOWN {
            DOWNS.fetch_add(1, Ordering::SeqCst);
            let own = self.is_own_window(info.pt);
            let text_cursor = self.text_cursor();
            if self.gesture.on_down(info.pt.x, info.pt.y, info.time, own, text_cursor) {
                app::post_message(app::WM_APP_OUTSIDE_CLICK, 0, 0);
            }
        } else if let Some(delay) = self.gesture.on_up(info.pt.x, info.pt.y, is_key_down(VK_SHIFT)) {
            unsafe {
                PostThreadMessageW(self.capture_thread, WM_AUTO_CAPTURE, delay as usize, downs() as isize);
            }
        }
    }
}

// Runs for every mouse event of the system: keep it short and panic-free.
unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let message = wparam as u32;
    if code == HC_ACTION && (message == WM_LBUTTONDOWN || message == WM_LBUTTONUP) {
        let info = &*(lparam as *const MSLLHOOKSTRUCT);
        CONTEXT.with(|ctx| {
            if let Ok(mut ctx) = ctx.try_borrow_mut() {
                if let Some(ctx) = ctx.as_mut() {
                    ctx.handle(message, info);
                }
            }
        });
    }
    CallNextHookEx(null_mut(), code, wparam, lparam)
}

pub struct MouseWatcher {
    thread_id: u32,
    handle: Option<JoinHandle<()>>,
}

impl MouseWatcher {
    /// Installs the hook; selections are sent to `capture_thread`.
    pub fn start(capture_thread: u32) -> Option<MouseWatcher> {
        let (ready_tx, ready_rx) = mpsc::channel::<Option<u32>>();
        let handle = std::thread::Builder::new()
            .name("mouse-hook".into())
            .spawn(move || run(capture_thread, ready_tx))
            .ok()?;
        match ready_rx.recv_timeout(Duration::from_secs(5)) {
            Ok(Some(thread_id)) => Some(MouseWatcher { thread_id, handle: Some(handle) }),
            _ => {
                let _ = handle.join();
                None
            }
        }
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

impl Drop for MouseWatcher {
    fn drop(&mut self) {
        self.stop();
    }
}

fn run(capture_thread: u32, ready: mpsc::Sender<Option<u32>>) {
    unsafe {
        let mut msg: MSG = zeroed();
        PeekMessageW(&mut msg, null_mut(), 0, 0, PM_NOREMOVE);
        let mut gesture = Gesture::new();
        gesture.dbl_time = GetDoubleClickTime();
        gesture.dbl_cx = GetSystemMetrics(SM_CXDOUBLECLK) / 2;
        gesture.dbl_cy = GetSystemMetrics(SM_CYDOUBLECLK) / 2;
        let non_text_cursors = NON_TEXT_CURSOR_IDS
            .iter()
            .map(|&id| LoadCursorW(null_mut(), id as usize as PCWSTR))
            .filter(|h| !h.is_null())
            .collect();
        CONTEXT.with(|ctx| {
            *ctx.borrow_mut() = Some(HookContext {
                gesture,
                own_pid: GetCurrentProcessId(),
                non_text_cursors,
                capture_thread,
            })
        });

        let hook = SetWindowsHookExW(WH_MOUSE_LL, Some(hook_proc), GetModuleHandleW(null()), 0);
        if hook.is_null() {
            crate::log_error!(
                "SetWindowsHookEx(WH_MOUSE_LL) failed, error {}",
                std::io::Error::last_os_error().raw_os_error().unwrap_or(0)
            );
            let _ = ready.send(None);
            return;
        }
        crate::log_info!("Auto mode: mouse hook installed");
        let _ = ready.send(Some(GetCurrentThreadId()));
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        UnhookWindowsHookEx(hook);
        crate::log_info!("Auto mode: mouse hook removed");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gesture(g: &mut Gesture, t: u32, dx: i32, shift: bool) -> Option<u32> {
        g.on_down(100, 100, t, false, true);
        g.on_up(100 + dx, 100, shift)
    }

    #[test]
    fn drag_triggers_without_any_key() {
        assert_eq!(gesture(&mut Gesture::new(), 1000, 40, false), Some(DRAG_DELAY_MS));
    }

    #[test]
    fn plain_click_is_ignored() {
        assert_eq!(gesture(&mut Gesture::new(), 1000, 2, false), None);
    }

    #[test]
    fn double_click_triggers() {
        let mut g = Gesture::new();
        assert_eq!(gesture(&mut g, 1000, 0, false), None);
        assert_eq!(gesture(&mut g, 1200, 0, false), Some(MULTI_CLICK_DELAY_MS));
    }

    #[test]
    fn slow_second_click_is_not_double_click() {
        let mut g = Gesture::new();
        gesture(&mut g, 1000, 0, false);
        let too_late = 1000 + g.dbl_time + 1;
        assert_eq!(gesture(&mut g, too_late, 0, false), None);
    }

    #[test]
    fn shift_click_extends_selection() {
        assert_eq!(gesture(&mut Gesture::new(), 1000, 0, true), Some(DRAG_DELAY_MS));
    }

    #[test]
    fn non_text_cursor_is_ignored() {
        let mut g = Gesture::new();
        assert!(g.on_down(100, 100, 1000, false, false));
        assert_eq!(g.on_up(160, 100, false), None);
    }

    #[test]
    fn own_window_is_ignored_and_not_an_outside_click() {
        let mut g = Gesture::new();
        assert!(!g.on_down(100, 100, 1000, true, true));
        assert_eq!(g.on_up(160, 100, false), None);
    }
}
