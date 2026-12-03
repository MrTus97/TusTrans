//! Shared helpers for the native Win32 windows.

use std::ffi::c_void;
use std::ptr::{null, null_mut};

use crate::win32::*;

pub mod popup;
pub mod settings;
pub mod toast;
pub mod tray;

pub const UI_FACE: &str = "Segoe UI";
/// Built into Windows 10/11; provides the pin/settings/close/swap glyphs.
pub const ICON_FACE: &str = "Segoe MDL2 Assets";

/// Logical pixels (96 DPI) to physical pixels at `dpi`.
pub fn scale(value: i32, dpi: u32) -> i32 {
    unsafe { MulDiv(value, dpi as i32, 96) }
}

pub fn create_font(face: &str, points: i32, dpi: u32, weight: i32) -> HFONT {
    let face = wide(face);
    unsafe {
        CreateFontW(
            -MulDiv(points, dpi as i32, 72),
            0, 0, 0, weight, 0, 0, 0,
            DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, DEFAULT_PITCH,
            face.as_ptr(),
        )
    }
}

/// A GDI font deleted when dropped.
pub struct Font(pub HFONT);

impl Font {
    pub fn new(face: &str, points: i32, dpi: u32, weight: i32) -> Font {
        Font(create_font(face, points, dpi, weight))
    }
}

impl Drop for Font {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                DeleteObject(self.0);
            }
        }
    }
}

/// A GDI brush deleted when dropped.
pub struct Brush(pub HBRUSH);

impl Brush {
    pub fn solid(color: COLORREF) -> Brush {
        Brush(unsafe { CreateSolidBrush(color) })
    }
}

impl Drop for Brush {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                DeleteObject(self.0);
            }
        }
    }
}

pub fn register_class(name: &str, proc_: WNDPROC, style: u32, background: HBRUSH, icon: HICON, icon_small: HICON) {
    let class = wide(name);
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style,
        lpfnWndProc: proc_,
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance(),
        hIcon: icon,
        hCursor: unsafe { LoadCursorW(null_mut(), 32512usize as PCWSTR) }, // IDC_ARROW
        hbrBackground: background,
        lpszMenuName: null(),
        lpszClassName: class.as_ptr(),
        hIconSm: icon_small,
    };
    unsafe {
        RegisterClassExW(&wc);
    }
}

/// Creates a visible child control.
pub fn child(class: &str, text: &str, style: u32, ex_style: u32, parent: HWND, id: i32) -> HWND {
    let (c, t) = (wide(class), wide(text));
    unsafe {
        CreateWindowExW(
            ex_style,
            c.as_ptr(),
            t.as_ptr(),
            WS_CHILD | WS_VISIBLE | style,
            0, 0, 10, 10,
            parent,
            id as isize as HMENU,
            hinstance(),
            null(),
        )
    }
}

pub fn set_font(hwnd: HWND, font: HFONT) {
    unsafe {
        SendMessageW(hwnd, WM_SETFONT, font as usize, 1);
    }
}

pub fn place(hwnd: HWND, x: i32, y: i32, w: i32, h: i32) {
    unsafe {
        MoveWindow(hwnd, x, y, w, h, 1);
    }
}

pub fn show(hwnd: HWND, visible: bool) {
    unsafe {
        ShowWindow(hwnd, if visible { SW_SHOW } else { SW_HIDE });
    }
}

pub fn is_checked(button: HWND) -> bool {
    unsafe { SendMessageW(button, BM_GETCHECK, 0, 0) as usize == BST_CHECKED }
}

pub fn set_checked(button: HWND, checked: bool) {
    unsafe {
        SendMessageW(button, BM_SETCHECK, if checked { BST_CHECKED } else { BST_UNCHECKED }, 0);
    }
}

pub fn combo_add(combo: HWND, text: &str) {
    let w = wide(text);
    unsafe {
        SendMessageW(combo, CB_ADDSTRING, 0, w.as_ptr() as isize);
    }
}

pub fn combo_select(combo: HWND, index: usize) {
    unsafe {
        SendMessageW(combo, CB_SETCURSEL, index, 0);
    }
}

pub fn combo_selected(combo: HWND) -> usize {
    let index = unsafe { SendMessageW(combo, CB_GETCURSEL, 0, 0) };
    index.max(0) as usize
}

pub fn combo_dropped(combo: HWND) -> bool {
    unsafe { SendMessageW(combo, CB_GETDROPPEDSTATE, 0, 0) != 0 }
}

/// Work area (screen minus taskbar) of the monitor containing `pt`.
pub fn work_area_at(pt: POINT) -> RECT {
    unsafe { monitor_work_area(MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST)) }
}

pub fn work_area_of(hwnd: HWND) -> RECT {
    unsafe { monitor_work_area(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST)) }
}

unsafe fn monitor_work_area(monitor: HMONITOR) -> RECT {
    let mut info: MONITORINFO = zeroed();
    info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(monitor, &mut info);
    info.rcWork
}

/// DPI of the monitor containing `pt`.
pub fn dpi_at(pt: POINT) -> u32 {
    unsafe {
        let monitor = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let (mut x, mut y) = (96u32, 96u32);
        if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y) == 0 && x > 0 {
            x
        } else {
            GetDpiForSystem()
        }
    }
}

pub fn cursor_pos() -> POINT {
    let mut pt = POINT::default();
    unsafe {
        GetCursorPos(&mut pt);
    }
    pt
}

/// Line height (tmHeight) of `font`.
pub fn line_height(font: HFONT) -> i32 {
    unsafe {
        let dc = GetDC(null_mut());
        let old = SelectObject(dc, font);
        let mut tm: TEXTMETRICW = zeroed();
        GetTextMetricsW(dc, &mut tm);
        SelectObject(dc, old);
        ReleaseDC(null_mut(), dc);
        tm.tmHeight
    }
}

/// Size of `text` in `font`; wrapped at `max_width` when given.
pub fn text_size(font: HFONT, text: &str, max_width: Option<i32>) -> (i32, i32) {
    let w = wide(text);
    unsafe {
        let dc = GetDC(null_mut());
        let old = SelectObject(dc, font);
        let mut rect = RECT { left: 0, top: 0, right: max_width.unwrap_or(10_000), bottom: 0 };
        let mut flags = DT_CALCRECT | DT_NOPREFIX;
        flags |= if max_width.is_some() { DT_WORDBREAK | DT_EDITCONTROL } else { DT_SINGLELINE };
        DrawTextW(dc, w.as_ptr(), -1, &mut rect, flags);
        SelectObject(dc, old);
        ReleaseDC(null_mut(), dc);
        (rect.right - rect.left, rect.bottom - rect.top)
    }
}

/// Windows 11 rounded corners (ignored on Windows 10).
pub fn set_round_corners(hwnd: HWND) {
    let pref: u32 = DWMWCP_ROUND;
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &pref as *const u32 as *const c_void,
            std::mem::size_of::<u32>() as u32,
        );
    }
}

/// Converts "\n" line breaks to the "\r\n" that EDIT controls need.
pub fn to_crlf(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\n', "\r\n")
}

/// Text of an EDIT control with plain "\n" line breaks.
pub fn edit_text(hwnd: HWND) -> String {
    window_text(hwnd).replace("\r\n", "\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crlf_conversion() {
        assert_eq!(to_crlf("a\nb\r\nc"), "a\r\nb\r\nc");
    }
}
