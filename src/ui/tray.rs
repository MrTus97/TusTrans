//! Notification-area (tray) icon: icon, tooltip, balloons and the menu.

use crate::win32::*;

const TRAY_ID: u32 = 1;

pub struct Tray {
    hwnd: HWND,
    callback_message: u32,
}

impl Tray {
    pub fn new(hwnd: HWND, callback_message: u32) -> Tray {
        Tray { hwnd, callback_message }
    }

    fn data(&self) -> NOTIFYICONDATAW {
        let mut data: NOTIFYICONDATAW = zeroed();
        data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = self.hwnd;
        data.uID = TRAY_ID;
        data
    }

    /// Adds the icon (again after Explorer restarts).
    pub fn add(&self, icon: HICON, tip: &str) {
        let mut data = self.data();
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
        data.uCallbackMessage = self.callback_message;
        data.hIcon = icon;
        fill_wide(&mut data.szTip, tip);
        unsafe {
            Shell_NotifyIconW(NIM_ADD, &data);
        }
        data.uVersion = NOTIFYICON_VERSION_4;
        unsafe {
            Shell_NotifyIconW(NIM_SETVERSION, &data);
        }
    }

    pub fn update(&self, icon: HICON, tip: &str) {
        let mut data = self.data();
        data.uFlags = NIF_ICON | NIF_TIP | NIF_SHOWTIP;
        data.hIcon = icon;
        fill_wide(&mut data.szTip, tip);
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &data);
        }
    }

    /// Windows notification ("balloon") from the tray icon.
    pub fn notify(&self, title: &str, text: &str, warning: bool) {
        let mut data = self.data();
        data.uFlags = NIF_INFO;
        fill_wide(&mut data.szInfoTitle, title);
        fill_wide(&mut data.szInfo, text);
        data.dwInfoFlags = if warning { NIIF_WARNING } else { NIIF_INFO };
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &data);
        }
    }

    pub fn remove(&self) {
        let data = self.data();
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &data);
        }
    }
}

pub struct MenuItem<'a> {
    pub id: usize,
    pub text: &'a str,
    pub checked: bool,
}

/// Shows a context menu at the cursor; returns the chosen id (0 = none).
/// `None` items are separators.
pub fn show_menu(owner: HWND, items: &[Option<MenuItem>]) -> usize {
    unsafe {
        let menu = CreatePopupMenu();
        for item in items {
            match item {
                Some(item) => {
                    let text = wide(item.text);
                    let flags = MF_STRING | if item.checked { MF_CHECKED } else { 0 };
                    AppendMenuW(menu, flags, item.id, text.as_ptr());
                }
                None => {
                    AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
                }
            }
        }
        let pt = super::cursor_pos();
        // Required so the menu closes when the user clicks elsewhere.
        SetForegroundWindow(owner);
        let chosen = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
            pt.x,
            pt.y,
            0,
            owner,
            std::ptr::null(),
        );
        PostMessageW(owner, WM_NULL, 0, 0);
        DestroyMenu(menu);
        chosen.max(0) as usize
    }
}
