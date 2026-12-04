//! Picks the screen region to read with OCR: the screen is frozen and dimmed,
//! the user drags a rectangle over the text; Esc or a right click cancels.

use std::cell::Cell;
use std::ptr::{null, null_mut};
use std::rc::Rc;

use super::{Brush, Font};
use crate::app;
use crate::ocr::Image;
use crate::win32::*;

pub const CLASS: &str = "TusTranSnip";

const HINT: &str = "Kéo chuột chọn vùng có chữ cần dịch   ·   Esc hoặc chuột phải: hủy";
const BORDER: COLORREF = rgb(0, 120, 215);
const HINT_BG: COLORREF = rgb(32, 33, 36);
/// A smaller drag is taken as a stray click.
const MIN_SIZE: i32 = 6;

/// A 32-bit top-down bitmap selected into its own memory DC.
struct Dib {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    width: i32,
    height: i32,
}

impl Dib {
    fn new(width: i32, height: i32) -> Option<Dib> {
        unsafe {
            let screen = GetDC(null_mut());
            let dc = CreateCompatibleDC(screen);
            ReleaseDC(null_mut(), screen);
            if dc.is_null() {
                return None;
            }
            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = width;
            info.bmiHeader.biHeight = -height; // top-down rows
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            info.bmiHeader.biCompression = BI_RGB;
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() || bits.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bitmap);
            Some(Dib { dc, bitmap, old, bits: bits as *mut u8, width, height })
        }
    }

    fn len(&self) -> usize {
        self.width as usize * self.height as usize * 4
    }

    fn pixels(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.bits, self.len()) }
    }
}

impl Drop for Dib {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

pub struct Snip {
    pub hwnd: HWND,
    shot: Dib,
    dimmed: Dib,
    /// Drag start, in client coordinates (= pixels of `shot`).
    anchor: Cell<Option<POINT>>,
    current: Cell<POINT>,
    /// Became the foreground window. Only then does losing activation mean
    /// the user switched away: if Windows refused us the foreground (e.g. an
    /// app running as administrator has it), activation can bounce back.
    was_foreground: Cell<bool>,
    hint: RECT,
    font: Font,
    dpi: u32,
    border: Brush,
    hint_bg: Brush,
}

fn rect_of(a: POINT, b: POINT) -> RECT {
    RECT { left: a.x.min(b.x), top: a.y.min(b.y), right: a.x.max(b.x) + 1, bottom: a.y.max(b.y) + 1 }
}

fn inflate(r: RECT, by: i32) -> RECT {
    RECT { left: r.left - by, top: r.top - by, right: r.right + by, bottom: r.bottom + by }
}

fn union(a: RECT, b: RECT) -> RECT {
    RECT { left: a.left.min(b.left), top: a.top.min(b.top), right: a.right.max(b.right), bottom: a.bottom.max(b.bottom) }
}

fn intersect(a: RECT, b: RECT) -> Option<RECT> {
    let r = RECT { left: a.left.max(b.left), top: a.top.max(b.top), right: a.right.min(b.right), bottom: a.bottom.min(b.bottom) };
    (r.left < r.right && r.top < r.bottom).then_some(r)
}

fn offset(r: RECT, dx: i32, dy: i32) -> RECT {
    RECT { left: r.left + dx, top: r.top + dy, right: r.right + dx, bottom: r.bottom + dy }
}

fn point_from_lparam(lparam: LPARAM) -> POINT {
    POINT { x: (lparam & 0xFFFF) as u16 as i16 as i32, y: ((lparam >> 16) & 0xFFFF) as u16 as i16 as i32 }
}

impl Snip {
    /// Freezes the screen in a hidden overlay window; `show` displays it.
    pub fn open() -> Option<Rc<Snip>> {
        let (x, y, w, h) = unsafe {
            (
                GetSystemMetrics(SM_XVIRTUALSCREEN),
                GetSystemMetrics(SM_YVIRTUALSCREEN),
                GetSystemMetrics(SM_CXVIRTUALSCREEN),
                GetSystemMetrics(SM_CYVIRTUALSCREEN),
            )
        };
        if w <= 0 || h <= 0 {
            crate::log_warn!("No screen to capture ({w}x{h})");
            return None;
        }
        let Some(shot) = Dib::new(w, h) else {
            crate::log_warn!("Cannot allocate a {w}x{h} screenshot");
            return None;
        };
        unsafe {
            let screen = GetDC(null_mut());
            let ok = BitBlt(shot.dc, 0, 0, w, h, screen, x, y, SRCCOPY | CAPTUREBLT) != 0;
            ReleaseDC(null_mut(), screen);
            GdiFlush();
            if !ok {
                crate::log_warn!("Screen capture failed: {}", std::io::Error::last_os_error());
                return None;
            }
        }
        let Some(dimmed) = Dib::new(w, h) else {
            crate::log_warn!("Cannot allocate a {w}x{h} screenshot");
            return None;
        };
        // Half brightness. DIB sections are page-aligned, so u32 access is fine.
        unsafe {
            let n = w as usize * h as usize;
            let src = std::slice::from_raw_parts(shot.bits as *const u32, n);
            let dst = std::slice::from_raw_parts_mut(dimmed.bits as *mut u32, n);
            for (d, s) in dst.iter_mut().zip(src) {
                *d = (s >> 1) & 0x007F_7F7F;
            }
        }

        let pt = super::cursor_pos();
        let dpi = super::dpi_at(pt);
        let s = |v: i32| super::scale(v, dpi);
        let font = Font::new(super::UI_FACE, 11, dpi, FW_NORMAL);
        let (tw, th) = super::text_size(font.0, HINT, None);
        let (hw, hh) = (tw + 2 * s(18), th + 2 * s(10));
        let area = super::work_area_at(pt);
        let left = area.left + ((area.right - area.left) - hw) / 2;
        let top = area.top + s(24);
        let hint = offset(RECT { left, top, right: left + hw, bottom: top + hh }, -x, -y);

        let class = wide(CLASS);
        let title = wide(crate::APP_NAME);
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                class.as_ptr(),
                title.as_ptr(),
                WS_POPUP,
                x, y, w, h,
                null_mut(), null_mut(), hinstance(), null(),
            )
        };
        if hwnd.is_null() {
            crate::log_warn!("Cannot create the selection window: {}", std::io::Error::last_os_error());
            return None;
        }
        Some(Rc::new(Snip {
            hwnd,
            shot,
            dimmed,
            anchor: Cell::new(None),
            current: Cell::new(POINT::default()),
            was_foreground: Cell::new(false),
            hint,
            font,
            dpi,
            border: Brush::solid(BORDER),
            hint_bg: Brush::solid(HINT_BG),
        }))
    }

    pub fn show(&self) {
        unsafe {
            ShowWindow(self.hwnd, SW_SHOW);
            force_foreground(self.hwnd);
            SetFocus(self.hwnd);
        }
        self.note_foreground();
    }

    fn note_foreground(&self) {
        if unsafe { GetForegroundWindow() } == self.hwnd {
            self.was_foreground.set(true);
        }
    }

    fn selection(&self) -> Option<RECT> {
        let anchor = self.anchor.get()?;
        let bounds = RECT { left: 0, top: 0, right: self.shot.width, bottom: self.shot.height };
        intersect(rect_of(anchor, self.current.get()), bounds)
    }

    fn border_width(&self) -> i32 {
        super::scale(2, self.dpi)
    }

    fn invalidate(&self, rect: RECT) {
        unsafe {
            InvalidateRect(self.hwnd, &inflate(rect, self.border_width() + 1), 0);
        }
    }

    /// Copy of `rect` from the frozen screen, fully opaque.
    fn crop(&self, rect: RECT) -> Image {
        let (w, h) = ((rect.right - rect.left) as usize, (rect.bottom - rect.top) as usize);
        let stride = self.shot.width as usize * 4;
        let pixels = self.shot.pixels();
        let mut out = Vec::with_capacity(w * h * 4);
        for y in rect.top as usize..rect.bottom as usize {
            let start = y * stride + rect.left as usize * 4;
            out.extend_from_slice(&pixels[start..start + w * 4]);
        }
        for p in out.as_chunks_mut::<4>().0 {
            p[3] = 255; // GDI leaves alpha at 0
        }
        Image::new(w, h, out)
    }

    fn on_button_down(&self, pt: POINT) {
        self.note_foreground(); // a click brings the overlay to the foreground
        self.anchor.set(Some(pt));
        self.current.set(pt);
        unsafe {
            SetCapture(self.hwnd);
            InvalidateRect(self.hwnd, &self.hint, 0); // the hint hides while dragging
        }
        self.invalidate(rect_of(pt, pt));
    }

    fn on_mouse_move(&self, pt: POINT) {
        let Some(old) = self.selection() else {
            return;
        };
        self.current.set(pt);
        if let Some(new) = self.selection() {
            self.invalidate(union(old, new));
        }
    }

    /// The selected region, or None after a stray click (selection restarts).
    fn on_button_up(&self, pt: POINT) -> Option<Image> {
        self.current.set(pt);
        let selection = self.selection();
        unsafe {
            ReleaseCapture();
        }
        match selection {
            Some(r) if r.right - r.left >= MIN_SIZE && r.bottom - r.top >= MIN_SIZE => Some(self.crop(r)),
            _ => {
                self.anchor.set(None);
                unsafe {
                    InvalidateRect(self.hwnd, null(), 0);
                }
                None
            }
        }
    }

    fn paint(&self) {
        unsafe {
            let mut ps: PAINTSTRUCT = zeroed();
            let dc = BeginPaint(self.hwnd, &mut ps);
            let area = ps.rcPaint;
            let (w, h) = (area.right - area.left, area.bottom - area.top);
            if w > 0 && h > 0 {
                // Compose off-screen, then copy once: no flicker while dragging.
                let mem = CreateCompatibleDC(dc);
                let bitmap = CreateCompatibleBitmap(dc, w, h);
                let old = SelectObject(mem, bitmap);
                BitBlt(mem, 0, 0, w, h, self.dimmed.dc, area.left, area.top, SRCCOPY);
                let to_mem = |r: RECT| offset(r, -area.left, -area.top);
                if let Some(sel) = self.selection() {
                    if let Some(i) = intersect(sel, area) {
                        let m = to_mem(i);
                        BitBlt(mem, m.left, m.top, m.right - m.left, m.bottom - m.top, self.shot.dc, i.left, i.top, SRCCOPY);
                    }
                    let b = self.border_width();
                    let o = to_mem(inflate(sel, b));
                    let s = to_mem(sel);
                    for strip in [
                        RECT { left: o.left, top: o.top, right: o.right, bottom: s.top },
                        RECT { left: o.left, top: s.bottom, right: o.right, bottom: o.bottom },
                        RECT { left: o.left, top: s.top, right: s.left, bottom: s.bottom },
                        RECT { left: s.right, top: s.top, right: o.right, bottom: s.bottom },
                    ] {
                        FillRect(mem, &strip, self.border.0);
                    }
                } else if intersect(self.hint, area).is_some() {
                    let r = to_mem(self.hint);
                    FillRect(mem, &r, self.hint_bg.0);
                    let old_font = SelectObject(mem, self.font.0);
                    SetTextColor(mem, rgb(255, 255, 255));
                    SetBkMode(mem, TRANSPARENT);
                    let mut text_rect = r;
                    let text = wide(HINT);
                    DrawTextW(mem, text.as_ptr(), -1, &mut text_rect, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
                    SelectObject(mem, old_font);
                }
                BitBlt(dc, area.left, area.top, w, h, mem, 0, 0, SRCCOPY);
                SelectObject(mem, old);
                DeleteObject(bitmap);
                DeleteDC(mem);
            }
            EndPaint(self.hwnd, &ps);
        }
    }
}

pub unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let Some(app) = app::try_app() else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };
    let snip = app.snip.borrow().clone();
    let Some(snip) = snip.filter(|s| s.hwnd == hwnd) else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };
    match msg {
        WM_PAINT => {
            snip.paint();
            0
        }
        WM_ERASEBKGND => 1,
        WM_SETCURSOR => {
            SetCursor(LoadCursorW(null_mut(), IDC_CROSS));
            1
        }
        WM_LBUTTONDOWN => {
            snip.on_button_down(point_from_lparam(lparam));
            0
        }
        WM_MOUSEMOVE => {
            snip.on_mouse_move(point_from_lparam(lparam));
            0
        }
        WM_LBUTTONUP => {
            if snip.anchor.get().is_some() {
                if let Some(image) = snip.on_button_up(point_from_lparam(lparam)) {
                    app.finish_snip(Some(image));
                }
            }
            0
        }
        WM_RBUTTONDOWN => {
            app.finish_snip(None);
            0
        }
        WM_KEYDOWN if wparam == VK_ESCAPE as usize => {
            app.finish_snip(None);
            0
        }
        WM_ACTIVATE => {
            if loword(wparam) != WA_INACTIVE {
                snip.note_foreground();
            } else if snip.was_foreground.get() {
                // Alt+Tab, Win key...: never leave a frozen screen behind.
                app.finish_snip(None);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
