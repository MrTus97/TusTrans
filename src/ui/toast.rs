//! Small dark notice near the mouse cursor that disappears by itself and never
//! takes focus or clicks (auto mode switched on/off, OCR progress...).

use std::cell::{Cell, RefCell};
use std::ptr::{null, null_mut};

use super::{Brush, Font};
use crate::win32::*;

pub const CLASS: &str = "TusTranToast";
const TIMER_HIDE: usize = 1;
const BG: COLORREF = rgb(32, 33, 36);

pub struct Toast {
    pub hwnd: HWND,
    text: RefCell<String>,
    font: RefCell<Option<Font>>,
    dpi: Cell<u32>,
    brush: Brush,
}

impl Toast {
    pub fn create() -> Toast {
        let class = wide(CLASS);
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED,
                class.as_ptr(),
                null(),
                WS_POPUP,
                0, 0, 10, 10,
                null_mut(), null_mut(), hinstance(), null(),
            )
        };
        unsafe {
            SetLayeredWindowAttributes(hwnd, 0, 235, LWA_ALPHA);
        }
        Toast { hwnd, text: RefCell::default(), font: RefCell::default(), dpi: Cell::new(0), brush: Brush::solid(BG) }
    }

    pub fn show_message(&self, message: &str, duration_ms: u32) {
        let pt = super::cursor_pos();
        let dpi = super::dpi_at(pt);
        if dpi != self.dpi.get() || self.font.borrow().is_none() {
            *self.font.borrow_mut() = Some(Font::new(super::UI_FACE, 10, dpi, FW_NORMAL));
            self.dpi.set(dpi);
        }
        let s = |v: i32| super::scale(v, dpi);
        let font = self.font.borrow().as_ref().map_or(null_mut(), |f| f.0);
        let (tw, th) = super::text_size(font, message, Some(s(360)));
        let (w, h) = (tw + 2 * s(14), th + 2 * s(9));
        let area = super::work_area_at(pt);
        let x = (pt.x + s(16)).min(area.right - w).max(area.left);
        let mut y = pt.y - h - s(12);
        if y < area.top {
            y = pt.y + s(24);
        }
        *self.text.borrow_mut() = message.to_string();
        unsafe {
            SetWindowPos(self.hwnd, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            SetWindowRgn(self.hwnd, CreateRoundRectRgn(0, 0, w + 1, h + 1, s(12), s(12)), 1);
            InvalidateRect(self.hwnd, null(), 1);
            SetTimer(self.hwnd, TIMER_HIDE, duration_ms, null());
        }
    }

    pub fn hide(&self) {
        unsafe {
            KillTimer(self.hwnd, TIMER_HIDE);
            ShowWindow(self.hwnd, SW_HIDE);
        }
    }

    fn paint(&self) {
        unsafe {
            let mut ps: PAINTSTRUCT = zeroed();
            let dc = BeginPaint(self.hwnd, &mut ps);
            let mut rect = RECT::default();
            GetClientRect(self.hwnd, &mut rect);
            FillRect(dc, &rect, self.brush.0);
            let font = self.font.borrow().as_ref().map_or(null_mut(), |f| f.0);
            let old = SelectObject(dc, font);
            SetTextColor(dc, rgb(255, 255, 255));
            SetBkMode(dc, TRANSPARENT);
            let s = |v: i32| super::scale(v, self.dpi.get());
            let mut inner = RECT {
                left: rect.left + s(14),
                top: rect.top + s(9),
                right: rect.right - s(14),
                bottom: rect.bottom - s(9),
            };
            let text = wide(&self.text.borrow());
            DrawTextW(dc, text.as_ptr(), -1, &mut inner, DT_WORDBREAK | DT_NOPREFIX | DT_EDITCONTROL);
            SelectObject(dc, old);
            EndPaint(self.hwnd, &ps);
        }
    }
}

pub unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let Some(app) = crate::app::try_app() else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };
    match msg {
        WM_PAINT => {
            app.toast.paint();
            0
        }
        WM_TIMER if wparam == TIMER_HIDE => {
            KillTimer(hwnd, TIMER_HIDE);
            ShowWindow(hwnd, SW_HIDE);
            0
        }
        WM_NCHITTEST => HTTRANSPARENT,
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
