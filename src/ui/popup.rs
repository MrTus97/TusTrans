//! The popup that shows the source text and its translation.

use std::cell::{Cell, RefCell};
use std::ptr::{null, null_mut};
use std::rc::Rc;

use super::{Brush, Font};
use crate::app::{self, Origin};
use crate::clipboard;
use crate::config::Config;
use crate::langdetect::detect_language;
use crate::languages::{pick_target, Lang};
use crate::ocr::OcrText;
use crate::translator::{Outcome, TranslationService};
use crate::win32::*;

pub const CLASS: &str = "TusTranPopup";
/// Longer selections (e.g. a whole Excel column) are cut to this length.
pub const MAX_TRANSLATE_CHARS: usize = 5000;

const ID_TITLE: i32 = 100;
const ID_PIN: i32 = 101;
const ID_SETTINGS: i32 = 102;
const ID_CLOSE: i32 = 103;
const ID_SRC_LABEL: i32 = 104;
const ID_SRC_COMBO: i32 = 105;
const ID_AUTO_LABEL: i32 = 106;
const ID_SWAP: i32 = 107;
const ID_SRC_EDIT: i32 = 108;
const ID_TGT_LABEL: i32 = 109;
const ID_TGT_COMBO: i32 = 110;
const ID_COPY: i32 = 111;
const ID_RESULT: i32 = 112;
const ID_STATUS: i32 = 113;
const ID_RETRY: i32 = 114;

const TIMER_DEBOUNCE: usize = 1;
const TIMER_FLASH: usize = 2;
const TIMER_DEACTIVATE: usize = 3;

const BG: COLORREF = rgb(250, 250, 250);
const EDIT_BG: COLORREF = rgb(255, 255, 255);
const BORDER: COLORREF = rgb(200, 200, 200);
const TEXT: COLORREF = rgb(20, 20, 20);
const GRAY: COLORREF = rgb(110, 110, 110);
const ERROR: COLORREF = rgb(198, 40, 40);

// Segoe MDL2 Assets glyphs.
const GLYPH_PIN: &str = "\u{E718}";
const GLYPH_SETTINGS: &str = "\u{E713}";
const GLYPH_CLOSE: &str = "\u{E8BB}";
const GLYPH_SWAP: &str = "\u{E8AB}";

#[derive(Clone, Copy)]
struct Controls {
    title: HWND,
    pin: HWND,
    settings: HWND,
    close: HWND,
    src_label: HWND,
    src_combo: HWND,
    auto_label: HWND,
    swap: HWND,
    src_edit: HWND,
    tgt_label: HWND,
    tgt_combo: HWND,
    copy: HWND,
    result: HWND,
    status: HWND,
    retry: HWND,
}

struct Fonts {
    ui: Font,
    text: Font,
    icon: Font,
}

pub struct Popup {
    pub hwnd: HWND,
    c: Controls,
    config: Rc<RefCell<Config>>,
    service: Rc<TranslationService>,
    dpi: Cell<u32>,
    fonts: RefCell<Option<Fonts>>,
    bg_brush: Brush,
    edit_brush: Brush,
    border_brush: Brush,
    request_id: Cell<u64>,
    /// The source language follows detection.
    source_auto: Cell<bool>,
    last_target: Cell<Lang>,
    /// Suppresses change handlers while we fill the controls ourselves.
    updating: Cell<bool>,
    /// The current request was cut to MAX_TRANSLATE_CHARS.
    truncated: Cell<bool>,
    /// (text, is_error) of the status line, restored after a flash message.
    status: RefCell<(String, bool)>,
    status_is_error: Cell<bool>,
    /// Appended to the status after a translation of OCR text: which engine
    /// read the text, and a warning if the reading is likely poor.
    ocr_note: RefCell<String>,
}

impl Popup {
    pub fn create(config: Rc<RefCell<Config>>, service: Rc<TranslationService>) -> Rc<Popup> {
        let class = wide(CLASS);
        let title = wide(crate::APP_NAME);
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_CONTROLPARENT,
                class.as_ptr(),
                title.as_ptr(),
                WS_POPUP | WS_CLIPCHILDREN,
                0, 0, 480, 240,
                null_mut(), null_mut(), hinstance(), null(),
            )
        };
        super::set_round_corners(hwnd);
        let child = |class: &str, text: &str, style: u32, ex: u32, id: i32| super::child(class, text, style, ex, hwnd, id);
        let button = WS_TABSTOP | BS_PUSHBUTTON;
        let c = Controls {
            title: child("STATIC", crate::APP_NAME, SS_NOPREFIX, 0, ID_TITLE),
            pin: child("BUTTON", GLYPH_PIN, WS_TABSTOP | BS_AUTOCHECKBOX | BS_PUSHLIKE, 0, ID_PIN),
            settings: child("BUTTON", GLYPH_SETTINGS, button, 0, ID_SETTINGS),
            close: child("BUTTON", GLYPH_CLOSE, button, 0, ID_CLOSE),
            src_label: child("STATIC", "Nguồn:", SS_NOPREFIX, 0, ID_SRC_LABEL),
            src_combo: child("COMBOBOX", "", WS_TABSTOP | CBS_DROPDOWNLIST | WS_VSCROLL, 0, ID_SRC_COMBO),
            auto_label: child("STATIC", "(tự nhận diện)", SS_NOPREFIX, 0, ID_AUTO_LABEL),
            swap: child("BUTTON", GLYPH_SWAP, button, 0, ID_SWAP),
            src_edit: child(
                "EDIT",
                "",
                WS_TABSTOP | ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN,
                WS_EX_CLIENTEDGE,
                ID_SRC_EDIT,
            ),
            tgt_label: child("STATIC", "Đích:", SS_NOPREFIX, 0, ID_TGT_LABEL),
            tgt_combo: child("COMBOBOX", "", WS_TABSTOP | CBS_DROPDOWNLIST | WS_VSCROLL, 0, ID_TGT_COMBO),
            copy: child("BUTTON", "Copy", button, 0, ID_COPY),
            result: child("EDIT", "", WS_TABSTOP | ES_MULTILINE | ES_AUTOVSCROLL | ES_READONLY, WS_EX_CLIENTEDGE, ID_RESULT),
            status: child("STATIC", "", SS_LEFT | SS_NOPREFIX, 0, ID_STATUS),
            retry: child("BUTTON", "Thử lại", button, 0, ID_RETRY),
        };
        for combo in [c.src_combo, c.tgt_combo] {
            for lang in Lang::ALL {
                super::combo_add(combo, lang.name());
            }
        }
        unsafe {
            // Default limit is 32K characters; 0 = as much as memory allows.
            SendMessageW(c.src_edit, EM_SETLIMITTEXT, 0, 0);
            SendMessageW(c.result, EM_SETLIMITTEXT, 0, 0);
        }
        super::show(c.retry, false);
        let target = config.borrow().target_lang;
        let popup = Rc::new(Popup {
            hwnd,
            c,
            config,
            service,
            dpi: Cell::new(0),
            fonts: RefCell::new(None),
            bg_brush: Brush::solid(BG),
            edit_brush: Brush::solid(EDIT_BG),
            border_brush: Brush::solid(BORDER),
            request_id: Cell::new(0),
            source_auto: Cell::new(true),
            last_target: Cell::new(target),
            updating: Cell::new(false),
            truncated: Cell::new(false),
            status: RefCell::new((String::new(), false)),
            status_is_error: Cell::new(false),
            ocr_note: RefCell::new(String::new()),
        });
        popup.apply_dpi(unsafe { GetDpiForSystem() });
        popup
    }

    // ---- public -------------------------------------------------------

    /// Shows the popup for `text` (None/empty = open it for typing).
    /// From auto mode the popup does not take the focus away from the app the
    /// user is reading; it closes on the next click elsewhere instead.
    pub fn show_with_text(&self, text: Option<String>, origin: Origin) {
        if origin != Origin::Ocr {
            self.ocr_note.borrow_mut().clear();
        }
        let text = text.map(|t| t.trim().to_string()).unwrap_or_default();
        let cfg = self.config.borrow().clone();
        self.source_auto.set(cfg.source_lang.is_none());
        let source = if !text.is_empty() {
            cfg.source_lang.or_else(|| detect_language(&text)).unwrap_or_else(|| self.source())
        } else {
            cfg.source_lang.unwrap_or_else(|| self.source())
        };
        let target = pick_target(source, cfg.target_lang, cfg.fallback_target_lang);

        self.updating.set(true);
        super::combo_select(self.c.src_combo, source.index());
        super::combo_select(self.c.tgt_combo, target.index());
        set_window_text(self.c.src_edit, &super::to_crlf(&text));
        set_window_text(self.c.result, "");
        self.updating.set(false);

        self.last_target.set(target);
        self.request_id.set(0);
        unsafe {
            KillTimer(self.hwnd, TIMER_DEBOUNCE);
        }
        super::show(self.c.retry, false);
        super::show(self.c.auto_label, self.source_auto.get());
        if text.is_empty() && origin == Origin::Hotkey {
            self.set_status(
                "Không lấy được text đang bôi đen (chưa bôi đen, hoặc app đang chạy quyền Admin). \
                 Có thể gõ hoặc dán text vào ô trên.",
                false,
            );
        } else {
            self.set_status("", false);
        }

        let pinned_visible = is_visible(self.hwnd) && super::is_checked(self.c.pin);
        if pinned_visible {
            self.layout();
        } else {
            let pt = super::cursor_pos();
            let dpi = super::dpi_at(pt);
            if dpi != self.dpi.get() {
                self.apply_dpi(dpi);
            } else {
                self.layout();
            }
            self.move_near(pt);
        }

        unsafe {
            if origin == Origin::Auto {
                ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            } else {
                ShowWindow(self.hwnd, SW_SHOW);
                force_foreground(self.hwnd);
                SetFocus(if text.is_empty() { self.c.src_edit } else { self.c.result });
            }
        }
        if !text.is_empty() {
            self.translate();
        }
    }

    /// Shows and translates text read from the screen (OCR).
    pub fn show_ocr_text(&self, found: OcrText) {
        let mut note = format!(" · chữ đọc bằng {}", found.engine);
        if let Some(warning) = &found.warning {
            note += &format!("\n{warning}");
        }
        *self.ocr_note.borrow_mut() = note;
        self.show_with_text(Some(found.text), Origin::Ocr);
    }

    /// Opens the popup empty, with `message` in the status line.
    pub fn show_notice(&self, message: &str, error: bool) {
        self.show_with_text(None, Origin::Manual);
        self.set_status(message, error);
    }

    pub fn hide(&self) {
        unsafe {
            ShowWindow(self.hwnd, SW_HIDE);
            KillTimer(self.hwnd, TIMER_DEBOUNCE);
        }
        self.request_id.set(0); // ignore results that arrive after closing
    }

    /// The user clicked in another app (seen by the auto-mode mouse hook).
    pub fn hide_on_outside_click(&self) {
        if is_visible(self.hwnd) && !super::is_checked(self.c.pin) && self.config.borrow().close_on_focus_out {
            self.hide();
        }
    }

    /// Font size / width changed in Settings.
    pub fn apply_config(&self) {
        self.apply_dpi(self.dpi.get().max(96));
    }

    pub fn on_translated(&self, request_id: u64, outcome: Outcome) {
        if request_id != self.request_id.get() {
            return; // outdated: text or languages changed since
        }
        if outcome.ok {
            set_window_text(self.c.result, &super::to_crlf(&outcome.text));
            let timing =
                if outcome.cached { "từ bộ nhớ đệm".to_string() } else { format!("{:.2}s", outcome.elapsed) };
            let note = if self.truncated.get() { " · chỉ dịch 5.000 ký tự đầu" } else { "" };
            let ocr = self.ocr_note.borrow().clone();
            self.set_status(&format!("{} · {timing}{note}{ocr}", outcome.engine_name), false);
        } else {
            self.set_status(&outcome.error, true);
            super::show(self.c.retry, true);
            self.layout();
        }
    }

    // ---- translation --------------------------------------------------

    fn source(&self) -> Lang {
        Lang::from_index(super::combo_selected(self.c.src_combo)).unwrap_or(Lang::En)
    }

    fn target(&self) -> Lang {
        Lang::from_index(super::combo_selected(self.c.tgt_combo)).unwrap_or(Lang::Vi)
    }

    fn translate(&self) {
        super::show(self.c.retry, false);
        let full = super::edit_text(self.c.src_edit);
        let full = full.trim();
        let truncated = full.chars().count() > MAX_TRANSLATE_CHARS;
        let text: String = if truncated { full.chars().take(MAX_TRANSLATE_CHARS).collect() } else { full.to_string() };
        self.truncated.set(truncated);
        self.last_target.set(self.target());
        if text.is_empty() {
            self.request_id.set(0);
            set_window_text(self.c.result, "");
            self.set_status("", false);
            return;
        }
        if self.source() == self.target() {
            self.request_id.set(0);
            set_window_text(self.c.result, &super::to_crlf(&text));
            self.set_status("Ngôn ngữ nguồn và đích giống nhau.", false);
            return;
        }
        self.set_status("Đang dịch…", false);
        self.request_id.set(self.service.request(&text, self.source(), self.target()));
    }

    // ---- user actions -------------------------------------------------

    fn on_source_lang_changed(&self) {
        self.source_auto.set(false);
        super::show(self.c.auto_label, false);
        if self.source() == self.target() {
            let cfg = self.config.borrow().clone();
            let target = pick_target(self.source(), cfg.target_lang, cfg.fallback_target_lang);
            super::combo_select(self.c.tgt_combo, target.index());
        }
        self.translate();
    }

    fn on_target_lang_changed(&self) {
        let target = self.target();
        if self.source() == target {
            // Picked the source language as target: swap the source to the old target.
            let mut previous = self.last_target.get();
            if previous == target {
                previous = Lang::ALL.into_iter().find(|&l| l != target).unwrap_or(Lang::En);
            }
            super::combo_select(self.c.src_combo, previous.index());
            self.source_auto.set(false);
            super::show(self.c.auto_label, false);
        }
        self.translate();
    }

    fn on_source_edit_settled(&self) {
        if self.source_auto.get() {
            if let Some(detected) = detect_language(&super::edit_text(self.c.src_edit)) {
                if detected != self.source() {
                    super::combo_select(self.c.src_combo, detected.index());
                    if detected == self.target() {
                        let cfg = self.config.borrow().clone();
                        let target = pick_target(detected, cfg.target_lang, cfg.fallback_target_lang);
                        super::combo_select(self.c.tgt_combo, target.index());
                    }
                }
            }
        }
        self.translate();
    }

    fn swap(&self) {
        let (source, target) = (self.source(), self.target());
        let result = super::edit_text(self.c.result).trim().to_string();
        self.updating.set(true);
        super::combo_select(self.c.src_combo, target.index());
        super::combo_select(self.c.tgt_combo, source.index());
        if !result.is_empty() {
            set_window_text(self.c.src_edit, &super::to_crlf(&result));
            set_window_text(self.c.result, "");
        }
        self.updating.set(false);
        self.source_auto.set(false);
        super::show(self.c.auto_label, false);
        unsafe {
            KillTimer(self.hwnd, TIMER_DEBOUNCE);
        }
        self.translate();
    }

    fn copy_result(&self) {
        let text = window_text(self.c.result);
        if !text.is_empty() && clipboard::set_text(self.hwnd, &text, false) {
            self.flash_status("Đã copy bản dịch.");
        }
    }

    // ---- status ---------------------------------------------------------

    fn set_status(&self, text: &str, error: bool) {
        *self.status.borrow_mut() = (text.to_string(), error);
        unsafe {
            KillTimer(self.hwnd, TIMER_FLASH);
        }
        self.render_status(text, error);
    }

    fn render_status(&self, text: &str, error: bool) {
        self.status_is_error.set(error);
        set_window_text(self.c.status, text);
        unsafe {
            InvalidateRect(self.c.status, null(), 1);
        }
        self.layout();
    }

    fn flash_status(&self, text: &str) {
        self.render_status(text, false);
        unsafe {
            SetTimer(self.hwnd, TIMER_FLASH, 1500, null());
        }
    }

    // ---- layout -------------------------------------------------------

    fn apply_dpi(&self, dpi: u32) {
        let font_size = self.config.borrow().font_size as i32;
        let fonts = Fonts {
            ui: Font::new(super::UI_FACE, 9, dpi, FW_NORMAL),
            text: Font::new(super::UI_FACE, font_size, dpi, FW_NORMAL),
            icon: Font::new(super::ICON_FACE, 10, dpi, FW_NORMAL),
        };
        let c = self.c;
        for hwnd in [c.title, c.src_label, c.src_combo, c.auto_label, c.tgt_label, c.tgt_combo, c.copy, c.status, c.retry] {
            super::set_font(hwnd, fonts.ui.0);
        }
        for hwnd in [c.pin, c.settings, c.close, c.swap] {
            super::set_font(hwnd, fonts.icon.0);
        }
        for hwnd in [c.src_edit, c.result] {
            super::set_font(hwnd, fonts.text.0);
            let margin = super::scale(4, dpi) as isize;
            unsafe {
                SendMessageW(hwnd, EM_SETMARGINS, EC_LEFTMARGIN | EC_RIGHTMARGIN, (margin | (margin << 16)) as LPARAM);
            }
        }
        // Old fonts are deleted only after the controls use the new ones.
        *self.fonts.borrow_mut() = Some(fonts);
        self.dpi.set(dpi);
        self.layout();
    }

    /// Height for an EDIT showing between `min` and `max` lines at `width`.
    fn edit_height(&self, edit: HWND, width: i32, min_lines: i32, max_lines: i32, line_h: i32) -> i32 {
        let dpi = self.dpi.get();
        unsafe {
            let mut rect = RECT::default();
            GetWindowRect(edit, &mut rect);
            // Apply the width first so the line count reflects word wrapping.
            SetWindowPos(edit, null_mut(), 0, 0, width, (rect.bottom - rect.top).max(1), SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
            let lines = SendMessageW(edit, EM_GETLINECOUNT, 0, 0).max(1) as i32;
            set_vscroll(edit, lines > max_lines);
            let frame = 2 * GetSystemMetricsForDpi(SM_CYEDGE, dpi);
            lines.clamp(min_lines, max_lines) * line_h + frame + super::scale(4, dpi)
        }
    }

    fn layout(&self) {
        let fonts = self.fonts.borrow();
        let Some(fonts) = fonts.as_ref() else {
            return;
        };
        let dpi = self.dpi.get();
        let s = |v: i32| super::scale(v, dpi);
        let c = self.c;
        let width = s(self.config.borrow().popup_width as i32);
        let pad = s(12);
        let inner = width - 2 * pad;
        let (button_w, row_h) = (s(32), s(26));
        let mut y = s(8);

        // Header: title + pin / settings / close.
        super::place(c.close, width - pad - button_w, y, button_w, row_h);
        super::place(c.settings, width - pad - 2 * button_w - s(2), y, button_w, row_h);
        super::place(c.pin, width - pad - 3 * button_w - s(4), y, button_w, row_h);
        super::place(c.title, pad, y + s(5), inner - 3 * button_w - s(8), s(18));
        y += row_h + s(6);

        // Source row.
        let label_w = super::text_size(fonts.ui.0, "Nguồn:", None).0.max(super::text_size(fonts.ui.0, "Đích:", None).0) + s(8);
        let combo_w = s(130);
        super::place(c.src_label, pad, y + s(5), label_w, s(18));
        super::place(c.src_combo, pad + label_w, y, combo_w, s(200));
        super::place(c.auto_label, pad + label_w + combo_w + s(8), y + s(5), s(150), s(18));
        super::place(c.swap, width - pad - button_w, y, button_w, row_h);
        y += row_h + s(6);

        let line_h = super::line_height(fonts.text.0);
        let src_h = self.edit_height(c.src_edit, inner, 2, 6, line_h);
        super::place(c.src_edit, pad, y, inner, src_h);
        y += src_h + s(8);

        // Target row.
        let copy_w = s(76);
        super::place(c.tgt_label, pad, y + s(5), label_w, s(18));
        super::place(c.tgt_combo, pad + label_w, y, combo_w, s(200));
        super::place(c.copy, width - pad - copy_w, y, copy_w, row_h);
        y += row_h + s(6);

        let result_h = self.edit_height(c.result, inner, 2, 12, line_h);
        super::place(c.result, pad, y, inner, result_h);
        y += result_h + s(6);

        // Footer: status (wraps) + retry button.
        let retry_visible = is_visible(c.retry);
        let retry_w = s(80);
        let status_w = if retry_visible { inner - retry_w - s(8) } else { inner };
        let status_text = window_text(c.status);
        let status_h = super::text_size(fonts.ui.0, &status_text, Some(status_w)).1.max(super::line_height(fonts.ui.0));
        super::place(c.status, pad, y, status_w, status_h);
        if retry_visible {
            super::place(c.retry, width - pad - retry_w, y - s(2), retry_w, row_h);
            y += status_h.max(row_h - s(2));
        } else {
            y += status_h;
        }
        y += s(10);

        unsafe {
            SetWindowPos(self.hwnd, null_mut(), 0, 0, width, y, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
            InvalidateRect(self.hwnd, null(), 1);
        }
        if is_visible(self.hwnd) {
            self.keep_on_screen();
        }
    }

    fn move_near(&self, pt: POINT) {
        let s = |v: i32| super::scale(v, self.dpi.get());
        let area = super::work_area_at(pt);
        let mut rect = RECT::default();
        unsafe {
            GetWindowRect(self.hwnd, &mut rect);
        }
        let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
        let mut x = pt.x + s(12);
        let mut y = pt.y + s(18);
        if x + w > area.right {
            x = area.right - w;
        }
        if y + h > area.bottom {
            y = pt.y - h - s(12); // not enough room below: open above the cursor
        }
        unsafe {
            SetWindowPos(self.hwnd, null_mut(), x.max(area.left), y.max(area.top), 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }

    fn keep_on_screen(&self) {
        let area = super::work_area_of(self.hwnd);
        let mut rect = RECT::default();
        unsafe {
            GetWindowRect(self.hwnd, &mut rect);
        }
        let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
        let mut x = rect.left;
        let mut y = rect.top;
        if rect.right > area.right {
            x = (area.right - w).max(area.left);
        }
        if rect.bottom > area.bottom {
            y = (area.bottom - h).max(area.top);
        }
        if (x, y) != (rect.left, rect.top) {
            unsafe {
                SetWindowPos(self.hwnd, null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            }
        }
    }

    fn hide_if_inactive(&self) {
        let foreground = unsafe { GetForegroundWindow() };
        if is_visible(self.hwnd)
            && foreground != self.hwnd
            && !super::is_checked(self.c.pin)
            && self.config.borrow().close_on_focus_out
            && !super::combo_dropped(self.c.src_combo)
            && !super::combo_dropped(self.c.tgt_combo)
        {
            self.hide();
        }
    }

    fn paint(&self) {
        unsafe {
            let mut ps: PAINTSTRUCT = zeroed();
            let dc = BeginPaint(self.hwnd, &mut ps);
            let mut rect = RECT::default();
            GetClientRect(self.hwnd, &mut rect);
            FillRect(dc, &rect, self.bg_brush.0);
            FrameRect(dc, &rect, self.border_brush.0);
            EndPaint(self.hwnd, &ps);
        }
    }

    fn color_static(&self, dc: HDC, control: HWND) -> LRESULT {
        let c = self.c;
        unsafe {
            if control == c.result {
                // Read-only EDITs ask for static colors; keep them white.
                SetTextColor(dc, TEXT);
                SetBkColor(dc, EDIT_BG);
                return self.edit_brush.0 as LRESULT;
            }
            let color = if control == c.status && self.status_is_error.get() {
                ERROR
            } else if control == c.status || control == c.title || control == c.auto_label {
                GRAY
            } else {
                TEXT
            };
            SetTextColor(dc, color);
            SetBkColor(dc, BG);
            self.bg_brush.0 as LRESULT
        }
    }

    fn on_command(&self, id: i32, code: u16) {
        match (id, code) {
            (ID_PIN, BN_CLICKED) => {
                if !super::is_checked(self.c.pin) {
                    self.hide_if_inactive();
                }
            }
            (ID_SETTINGS, BN_CLICKED) => {
                self.hide();
                app::post_message(app::WM_APP_OPEN_SETTINGS, 0, 0);
            }
            (ID_CLOSE, BN_CLICKED) => self.hide(),
            (ID_SWAP, BN_CLICKED) => self.swap(),
            (ID_COPY, BN_CLICKED) => self.copy_result(),
            (ID_RETRY, BN_CLICKED) => self.translate(),
            (ID_SRC_COMBO, CBN_SELCHANGE) if !self.updating.get() => self.on_source_lang_changed(),
            (ID_TGT_COMBO, CBN_SELCHANGE) if !self.updating.get() => self.on_target_lang_changed(),
            (ID_SRC_EDIT, EN_CHANGE) if !self.updating.get() => unsafe {
                SetTimer(self.hwnd, TIMER_DEBOUNCE, 600, null());
                self.layout(); // the box grows with the text
            },
            _ => {}
        }
    }
}

/// Shows the vertical scrollbar only when the text is taller than the box.
fn set_vscroll(edit: HWND, on: bool) {
    unsafe {
        let style = GetWindowLongPtrW(edit, GWL_STYLE);
        let has = style & WS_VSCROLL as isize != 0;
        if has != on {
            let new = if on { style | WS_VSCROLL as isize } else { style & !(WS_VSCROLL as isize) };
            SetWindowLongPtrW(edit, GWL_STYLE, new);
            SetWindowPos(edit, null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        }
    }
}

pub unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let Some(app) = app::try_app() else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };
    let popup = app.popup.clone();
    if popup.hwnd != hwnd {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    match msg {
        WM_PAINT => {
            popup.paint();
            0
        }
        WM_ERASEBKGND => 1,
        WM_CTLCOLORSTATIC => popup.color_static(wparam as HDC, lparam as HWND),
        WM_CTLCOLOREDIT => {
            SetTextColor(wparam as HDC, TEXT);
            SetBkColor(wparam as HDC, EDIT_BG);
            popup.edit_brush.0 as LRESULT
        }
        WM_CTLCOLORBTN => popup.bg_brush.0 as LRESULT,
        WM_NCHITTEST => {
            // Empty areas and labels drag the window.
            let hit = DefWindowProcW(hwnd, msg, wparam, lparam);
            if hit == HTCLIENT {
                HTCAPTION
            } else {
                hit
            }
        }
        WM_COMMAND => {
            popup.on_command(loword(wparam) as i32, hiword(wparam));
            0
        }
        WM_TIMER => {
            KillTimer(hwnd, wparam);
            match wparam {
                TIMER_DEBOUNCE => popup.on_source_edit_settled(),
                TIMER_FLASH => {
                    let (text, error) = popup.status.borrow().clone();
                    popup.render_status(&text, error);
                }
                TIMER_DEACTIVATE => popup.hide_if_inactive(),
                _ => {}
            }
            0
        }
        WM_ACTIVATE => {
            if loword(wparam) == WA_INACTIVE {
                // Short delay: combo drop-downs briefly take the activation.
                SetTimer(hwnd, TIMER_DEACTIVATE, 150, null());
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_DPICHANGED => {
            popup.apply_dpi(loword(wparam) as u32);
            let suggested = &*(lparam as *const RECT);
            SetWindowPos(hwnd, null_mut(), suggested.left, suggested.top, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            0
        }
        WM_CLOSE => {
            popup.hide();
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
