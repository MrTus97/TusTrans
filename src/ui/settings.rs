//! Settings window.

use std::cell::Cell;
use std::ptr::{null, null_mut};
use std::rc::Rc;

use super::Font;
use crate::app::{self, App};
use crate::autostart;
use crate::config::{default_config_path, Config};
use crate::engines::{self, ENGINES};
use crate::hotkey::{self, Hotkey};
use crate::languages::Lang;
use crate::win32::*;

pub const CLASS: &str = "TusTranSettings";

const ID_HOTKEY: i32 = 201;
const ID_AUTO: i32 = 202;
const ID_TOGGLE: i32 = 203;
const ID_SOURCE: i32 = 204;
const ID_TARGET: i32 = 205;
const ID_FALLBACK: i32 = 206;
const ID_ENGINE: i32 = 207;
const ID_TIMEOUT: i32 = 208;
const ID_FONT: i32 = 209;
const ID_WIDTH: i32 = 210;
const ID_RESTORE: i32 = 211;
const ID_CLOSE_OUT: i32 = 212;
const ID_AUTOSTART: i32 = 213;
const ID_HINT: i32 = 250; // all gray hint labels share this id

const CLIENT_WIDTH: i32 = 560;
const STYLE: u32 = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU;

#[derive(Clone, Copy)]
struct Controls {
    hotkey: HWND,
    auto: HWND,
    toggle: HWND,
    source: HWND,
    target: HWND,
    fallback: HWND,
    engine: HWND,
    engine_note: HWND,
    timeout: HWND,
    font: HWND,
    width: HWND,
    restore: HWND,
    close_out: HWND,
    autostart: HWND,
}

pub struct Settings {
    pub hwnd: HWND,
    c: Controls,
    _font: Font,
    accepted: Cell<bool>,
}

/// Lays controls out top to bottom, in logical pixels scaled to the DPI.
struct Builder {
    hwnd: HWND,
    dpi: u32,
    font: HFONT,
    y: i32,
}

impl Builder {
    fn s(&self, v: i32) -> i32 {
        super::scale(v, self.dpi)
    }

    /// `x` and `w` are logical pixels, `y` and `h` already scaled.
    #[allow(clippy::too_many_arguments)]
    fn add(&self, class: &str, text: &str, style: u32, ex: u32, id: i32, x: i32, y: i32, w: i32, h: i32) -> HWND {
        let hwnd = super::child(class, text, style, ex, self.hwnd, id);
        super::set_font(hwnd, self.font);
        super::place(hwnd, self.s(x), y, self.s(w), h);
        hwnd
    }

    /// Group box spanning from `top` to the current y.
    fn group(&mut self, title: &str, top: i32) {
        let h = self.y - top + self.s(8);
        self.add("BUTTON", title, BS_GROUPBOX, 0, -1, 12, top, CLIENT_WIDTH - 24, h);
        self.y += self.s(18);
    }

    fn label(&self, text: &str, y_offset: i32) {
        let y = self.y + self.s(y_offset);
        self.add("STATIC", text, SS_NOPREFIX, 0, -1, 26, y, 200, self.s(20));
    }

    /// Gray, wrapping hint under a field.
    fn hint(&mut self, text: &str, x: i32) {
        let w = CLIENT_WIDTH - 26 - x;
        let h = super::text_size(self.font, text, Some(self.s(w))).1;
        self.add("STATIC", text, SS_NOPREFIX, 0, ID_HINT, x, self.y, w, h);
        self.y += h + self.s(8);
    }

    fn combo(&self, id: i32, items: &[&str], selected: usize, w: i32) -> HWND {
        let combo = self.add("COMBOBOX", "", WS_TABSTOP | CBS_DROPDOWNLIST | WS_VSCROLL, 0, id, 232, self.y, w, self.s(200));
        for item in items {
            super::combo_add(combo, item);
        }
        super::combo_select(combo, selected);
        combo
    }

    fn number(&self, id: i32, value: u32, w: i32) -> HWND {
        self.add("EDIT", &value.to_string(), WS_TABSTOP | ES_NUMBER | ES_AUTOHSCROLL, WS_EX_CLIENTEDGE, id, 232, self.y, w, self.s(24))
    }

    fn checkbox(&self, id: i32, text: &str, checked: bool) -> HWND {
        let hwnd = self.add("BUTTON", text, WS_TABSTOP | BS_AUTOCHECKBOX, 0, id, 26, self.y, CLIENT_WIDTH - 52, self.s(22));
        super::set_checked(hwnd, checked);
        hwnd
    }

    fn hotkey_box(&self, id: i32, text: &str) -> HWND {
        let hwnd = self.add("msctls_hotkey32", "", WS_TABSTOP, WS_EX_CLIENTEDGE, id, 232, self.y, 200, self.s(24));
        if let Ok(hk) = hotkey::parse_hotkey(text) {
            unsafe {
                SendMessageW(hwnd, HKM_SETHOTKEY, hotkey::to_control_value(&hk), 0);
            }
        }
        hwnd
    }
}

impl Settings {
    pub fn open(config: &Config, icon_small: HICON, icon_big: HICON) -> Rc<Settings> {
        let pt = super::cursor_pos();
        let dpi = super::dpi_at(pt);
        let class = wide(CLASS);
        let title = wide(&format!("Cài đặt — {}", crate::APP_NAME));
        let hwnd = unsafe {
            CreateWindowExW(0, class.as_ptr(), title.as_ptr(), STYLE, 0, 0, 100, 100, null_mut(), null_mut(), hinstance(), null())
        };
        unsafe {
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL, icon_small as LPARAM);
            SendMessageW(hwnd, WM_SETICON, ICON_BIG, icon_big as LPARAM);
        }
        let font = Font::new(super::UI_FACE, 9, dpi, FW_NORMAL);
        let mut b = Builder { hwnd, dpi, font: font.0, y: 0 };
        b.y = b.s(12);
        let lang_names: Vec<&str> = Lang::ALL.iter().map(|l| l.name()).collect();

        // --- How to open the popup ---
        let top = b.y;
        b.y += b.s(22);
        b.label("Phím tắt dịch:", 3);
        let hotkey = b.hotkey_box(ID_HOTKEY, &config.hotkey);
        b.y += b.s(30);
        b.hint("Bôi đen text rồi bấm phím này. Bấm vào ô rồi nhấn tổ hợp mới để đổi.", 232);
        let auto = b.checkbox(ID_AUTO, "Bật tự động dịch: bôi đen bằng chuột là dịch ngay, không cần bấm phím", config.auto_translate);
        b.y += b.s(28);
        b.label("Phím bật/tắt tự động dịch:", 3);
        let toggle = b.hotkey_box(ID_TOGGLE, &config.toggle_hotkey);
        b.y += b.s(30);
        b.hint(
            "Bôi đen = kéo chuột, nhấp đúp vào từ, hoặc Shift+click. Xóa ô này (Backspace) nếu chỉ muốn \
             bật/tắt từ menu icon dưới khay hệ thống.",
            232,
        );
        b.group("Cách mở popup dịch", top);

        // --- Languages ---
        let top = b.y;
        b.y += b.s(22);
        let mut source_items = vec!["Tự động nhận diện"];
        source_items.extend(&lang_names);
        b.label("Ngôn ngữ nguồn:", 3);
        let source = b.combo(ID_SOURCE, &source_items, config.source_lang.map_or(0, |l| l.index() + 1), 200);
        b.y += b.s(32);
        b.label("Ngôn ngữ đích:", 3);
        let target = b.combo(ID_TARGET, &lang_names, config.target_lang.index(), 200);
        b.y += b.s(32);
        b.label("Nếu text đã là ngôn ngữ đích:", 3);
        let fallback = b.combo(ID_FALLBACK, &lang_names, config.fallback_target_lang.index(), 200);
        b.y += b.s(32);
        b.group("Ngôn ngữ mặc định", top);

        // --- Engine ---
        let top = b.y;
        b.y += b.s(22);
        let engine_names: Vec<&str> = ENGINES.iter().map(|e| e.name).collect();
        let engine_index = ENGINES.iter().position(|e| e.id == config.engine).unwrap_or(0);
        b.label("Engine:", 3);
        let engine = b.combo(ID_ENGINE, &engine_names, engine_index, 260);
        b.y += b.s(32);
        let note_text = engines::info(&config.engine).description;
        let note_h = super::text_size(b.font, note_text, Some(b.s(CLIENT_WIDTH - 52))).1;
        let engine_note = b.add("STATIC", note_text, SS_NOPREFIX, 0, ID_HINT, 26, b.y, CLIENT_WIDTH - 52, note_h + b.s(4));
        b.y += note_h + b.s(10);
        b.label("Thời gian chờ tối đa (giây):", 3);
        let timeout = b.number(ID_TIMEOUT, config.request_timeout, 60);
        b.y += b.s(32);
        b.group("Engine dịch", top);

        // --- Other ---
        let top = b.y;
        b.y += b.s(22);
        b.label("Cỡ chữ popup:", 3);
        let font_box = b.number(ID_FONT, config.font_size, 60);
        b.y += b.s(32);
        b.label("Độ rộng popup (px):", 3);
        let width = b.number(ID_WIDTH, config.popup_width, 80);
        b.y += b.s(32);
        let restore = b.checkbox(ID_RESTORE, "Trả lại nội dung clipboard cũ sau khi lấy text", config.restore_clipboard);
        b.y += b.s(26);
        let close_out = b.checkbox(ID_CLOSE_OUT, "Tự đóng popup khi click ra ngoài (trừ khi đã ghim)", config.close_on_focus_out);
        b.y += b.s(26);
        let autostart_box = b.checkbox(ID_AUTOSTART, "Khởi động cùng Windows", autostart::is_enabled());
        b.y += b.s(26);
        b.group("Khác", top);

        // --- Buttons ---
        b.y += b.s(4);
        b.add("BUTTON", "Hủy", WS_TABSTOP | BS_PUSHBUTTON, 0, IDCANCEL, CLIENT_WIDTH - 12 - 90, b.y, 90, b.s(28));
        b.add("BUTTON", "Lưu", WS_TABSTOP | BS_DEFPUSHBUTTON, 0, IDOK, CLIENT_WIDTH - 12 - 186, b.y, 90, b.s(28));
        b.y += b.s(28) + b.s(12);

        // Size the window around the client area and center it on the monitor.
        let mut rect = RECT { left: 0, top: 0, right: b.s(CLIENT_WIDTH), bottom: b.y };
        unsafe {
            AdjustWindowRectExForDpi(&mut rect, STYLE, 0, 0, dpi);
        }
        let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
        let area = super::work_area_at(pt);
        let x = area.left + ((area.right - area.left) - w).max(0) / 2;
        let y = area.top + ((area.bottom - area.top) - h).max(0) / 2;
        unsafe {
            SetWindowPos(hwnd, null_mut(), x, y, w, h, SWP_NOZORDER);
            ShowWindow(hwnd, SW_SHOW);
            force_foreground(hwnd);
            SetFocus(hotkey);
        }

        let c = Controls {
            hotkey,
            auto,
            toggle,
            source,
            target,
            fallback,
            engine,
            engine_note,
            timeout,
            font: font_box,
            width,
            restore,
            close_out,
            autostart: autostart_box,
        };
        Rc::new(Settings { hwnd, c, _font: font, accepted: Cell::new(false) })
    }

    fn read_hotkey(control: HWND) -> Option<Result<Hotkey, String>> {
        let value = unsafe { SendMessageW(control, HKM_GETHOTKEY, 0, 0) } as usize;
        hotkey::from_control_value(value)
    }

    fn read_number(control: HWND, lo: u32, hi: u32, default: u32) -> u32 {
        window_text(control).trim().parse::<u32>().map(|v| v.clamp(lo, hi)).unwrap_or(default)
    }

    fn warn(&self, text: &str) {
        message_box(self.hwnd, text, crate::APP_NAME, MB_OK | MB_ICONWARNING);
    }

    fn save(&self, app: &App) {
        let c = self.c;
        let hotkey = match Self::read_hotkey(c.hotkey) {
            Some(Ok(hk)) => hk,
            Some(Err(e)) => return self.warn(&format!("Phím tắt dịch không hợp lệ: {e}")),
            None => return self.warn("Chưa chọn phím tắt dịch."),
        };
        let toggle = match Self::read_hotkey(c.toggle) {
            Some(Ok(hk)) => Some(hk),
            Some(Err(e)) => return self.warn(&format!("Phím bật/tắt tự động dịch không hợp lệ: {e}")),
            None => None,
        };
        if toggle.as_ref().is_some_and(|t| (t.modifiers, t.vk) == (hotkey.modifiers, hotkey.vk)) {
            return self.warn("Hai phím tắt phải khác nhau.");
        }
        let failed = app.register_hotkeys(&[
            (hotkey::SLOT_TRANSLATE, Some(&hotkey)),
            (hotkey::SLOT_TOGGLE, toggle.as_ref()),
        ]);
        if !failed.is_empty() {
            return self.warn(&format!("{} đang được ứng dụng khác dùng. Hãy chọn tổ hợp khác.", failed.join(", ")));
        }

        let defaults = Config::default();
        let updated = {
            let mut cfg = app.config.borrow_mut();
            cfg.hotkey = hotkey.text.clone();
            cfg.toggle_hotkey = toggle.map(|t| t.text).unwrap_or_default();
            cfg.auto_translate = super::is_checked(c.auto);
            cfg.source_lang = match super::combo_selected(c.source) {
                0 => None,
                i => Lang::from_index(i - 1),
            };
            cfg.target_lang = Lang::from_index(super::combo_selected(c.target)).unwrap_or(defaults.target_lang);
            cfg.fallback_target_lang =
                Lang::from_index(super::combo_selected(c.fallback)).unwrap_or(defaults.fallback_target_lang);
            cfg.engine = ENGINES[super::combo_selected(c.engine).min(ENGINES.len() - 1)].id.to_string();
            cfg.request_timeout = Self::read_number(c.timeout, 2, 60, defaults.request_timeout);
            cfg.font_size = Self::read_number(c.font, 8, 24, defaults.font_size);
            cfg.popup_width = Self::read_number(c.width, 320, 1200, defaults.popup_width);
            cfg.restore_clipboard = super::is_checked(c.restore);
            cfg.close_on_focus_out = super::is_checked(c.close_out);
            cfg.clone()
        };
        if let Err(e) = updated.save(&default_config_path()) {
            return self.warn(&format!("Không lưu được cài đặt: {e}"));
        }
        let want_autostart = super::is_checked(c.autostart);
        if want_autostart != autostart::is_enabled() {
            if let Err(e) = autostart::set_enabled(want_autostart) {
                self.warn(&format!("Không cập nhật được chế độ khởi động cùng Windows: {e}"));
            }
        }
        self.accepted.set(true);
        unsafe {
            DestroyWindow(self.hwnd);
        }
    }

    fn update_engine_note(&self) {
        let index = super::combo_selected(self.c.engine).min(ENGINES.len() - 1);
        set_window_text(self.c.engine_note, ENGINES[index].description);
    }
}

pub unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let Some(app) = app::try_app() else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };
    let settings = app.settings.borrow().clone();
    let Some(settings) = settings.filter(|s| s.hwnd == hwnd) else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };
    match msg {
        WM_COMMAND => {
            match (loword(wparam) as i32, hiword(wparam)) {
                (IDOK, _) => settings.save(&app),
                (IDCANCEL, _) => {
                    DestroyWindow(hwnd);
                }
                (ID_ENGINE, CBN_SELCHANGE) => settings.update_engine_note(),
                _ => {}
            }
            0
        }
        WM_CTLCOLORSTATIC => {
            let control = lparam as HWND;
            let dc = wparam as HDC;
            if GetWindowLongPtrW(control, GWLP_ID) == ID_HINT as isize {
                SetTextColor(dc, rgb(105, 105, 105)); // hints are gray
            }
            SetBkColor(dc, GetSysColor(COLOR_BTNFACE));
            GetSysColorBrush(COLOR_BTNFACE) as LRESULT
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            app::post_message(app::WM_APP_SETTINGS_CLOSED, settings.accepted.get() as usize, 0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
