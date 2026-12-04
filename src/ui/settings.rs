//! Settings window.

use std::cell::Cell;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::rc::Rc;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Mutex;

use super::Font;
use crate::app::{self, App};
use crate::autostart;
use crate::config::{default_config_path, Config};
use crate::engines::{self, ENGINES};
use crate::hotkey::{self, Hotkey};
use crate::languages::Lang;
use crate::ocr;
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
const ID_OCR_HOTKEY: i32 = 214;
const ID_OCR_INSTALL: i32 = 215;
const ID_HINT: i32 = 250; // all gray hint labels share this id

/// Posted to the Settings window by the Tesseract install thread.
const WM_INSTALL_PROGRESS: u32 = WM_APP + 40;
const WM_INSTALL_DONE: u32 = WM_APP + 41;

/// The Tesseract install running in the background. It outlives the Settings
/// window that started it: a window opened later shows its progress.
struct InstallState {
    running: bool,
    /// Progress text for the label next to the button.
    step: String,
    result: Option<Result<PathBuf, String>>,
}

static INSTALL: Mutex<InstallState> = Mutex::new(InstallState { running: false, step: String::new(), result: None });
/// The open Settings window (0 = none), told about install progress.
static INSTALL_WINDOW: AtomicIsize = AtomicIsize::new(0);

fn install_state() -> std::sync::MutexGuard<'static, InstallState> {
    INSTALL.lock().unwrap_or_else(|e| e.into_inner())
}

fn notify_install_window(msg: u32) {
    let hwnd = INSTALL_WINDOW.load(Ordering::Acquire);
    if hwnd != 0 {
        unsafe {
            PostMessageW(hwnd as HWND, msg, 0, 0);
        }
    }
}

/// OCR status text, and whether Tesseract can read Vietnamese. Asks Windows
/// which OCR languages exist through WinRT: done on a thread of its own.
fn describe_ocr(tesseract_path: &str) -> (String, bool) {
    let path = tesseract_path.to_string();
    std::thread::spawn(move || (ocr::describe_engines(&path), ocr::tesseract_reads_vietnamese(&path))).join().unwrap_or_default()
}

fn install_button_label(installed: bool) -> &'static str {
    if installed {
        "Cài lại Tesseract"
    } else {
        "Cài Tesseract (đọc tiếng Việt)"
    }
}

fn megabytes(bytes: u64) -> String {
    format!("{:.1}", bytes as f64 / (1 << 20) as f64).replace('.', ",")
}

fn step_text(step: &ocr::install::Step) -> String {
    use ocr::install::Step;
    match *step {
        Step::Downloading(done, total) if total > 0 => {
            format!("Đang tải... {}% ({} / {} MB)", done * 100 / total, megabytes(done), megabytes(total))
        }
        Step::Downloading(done, _) => format!("Đang tải... {} MB", megabytes(done)),
        Step::Unpacking => "Đang giải nén...".to_string(),
        Step::Checking => "Đang kiểm tra...".to_string(),
    }
}

/// Width of one column of group boxes. Two columns keep the window short
/// enough for a 1366x768 screen or a 1080p screen at 125%.
const COLUMN_WIDTH: i32 = 560;
/// X offset of the right column (its group boxes share the 12 px gutter).
const RIGHT_COLUMN: i32 = COLUMN_WIDTH - 12;
const CLIENT_WIDTH: i32 = RIGHT_COLUMN + COLUMN_WIDTH;
const STYLE: u32 = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU;

#[derive(Clone, Copy)]
struct Controls {
    hotkey: HWND,
    auto: HWND,
    toggle: HWND,
    ocr_hotkey: HWND,
    ocr_status: HWND,
    ocr_install: HWND,
    ocr_progress: HWND,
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

/// Lays controls out top to bottom in a column, in logical pixels scaled to the DPI.
struct Builder {
    hwnd: HWND,
    dpi: u32,
    font: HFONT,
    y: i32,
    /// Logical x offset of the current column.
    column: i32,
}

impl Builder {
    fn s(&self, v: i32) -> i32 {
        super::scale(v, self.dpi)
    }

    /// `x` (within the column) and `w` are logical pixels, `y` and `h` already scaled.
    #[allow(clippy::too_many_arguments)]
    fn add(&self, class: &str, text: &str, style: u32, ex: u32, id: i32, x: i32, y: i32, w: i32, h: i32) -> HWND {
        let hwnd = super::child(class, text, style, ex, self.hwnd, id);
        super::set_font(hwnd, self.font);
        super::place(hwnd, self.s(self.column + x), y, self.s(w), h);
        hwnd
    }

    /// Group box spanning from `top` to the current y.
    fn group(&mut self, title: &str, top: i32) {
        let h = self.y - top + self.s(8);
        self.add("BUTTON", title, BS_GROUPBOX, 0, -1, 12, top, COLUMN_WIDTH - 24, h);
        self.y += self.s(18);
    }

    fn label(&self, text: &str, y_offset: i32) {
        let y = self.y + self.s(y_offset);
        self.add("STATIC", text, SS_NOPREFIX, 0, -1, 26, y, 200, self.s(20));
    }

    /// Gray, wrapping hint under a field.
    fn hint(&mut self, text: &str, x: i32) {
        let w = COLUMN_WIDTH - 26 - x;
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
        let hwnd = self.add("BUTTON", text, WS_TABSTOP | BS_AUTOCHECKBOX, 0, id, 26, self.y, COLUMN_WIDTH - 52, self.s(22));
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
        let mut b = Builder { hwnd, dpi, font: font.0, y: 0, column: 0 };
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

        // --- OCR ---
        let top = b.y;
        b.y += b.s(22);
        b.label("Phím tắt:", 3);
        let ocr_hotkey = b.hotkey_box(ID_OCR_HOTKEY, &config.ocr_hotkey);
        b.y += b.s(30);
        b.hint(
            "Bấm phím rồi kéo chuột chọn vùng có chữ: ảnh, video, PDF scan, app không bôi đen được. \
             Xóa ô này (Backspace) để tắt phím.",
            26,
        );
        let (engines, has_vietnamese) = describe_ocr(&config.tesseract_path);
        // Room for one more line: the status gets longer once Tesseract is installed.
        let status_w = COLUMN_WIDTH - 52;
        let status_h = super::text_size(b.font, &engines, Some(b.s(status_w))).1 + super::text_size(b.font, "Ag", None).1;
        let ocr_status = b.add("STATIC", &engines, SS_NOPREFIX, 0, ID_HINT, 26, b.y, status_w, status_h);
        b.y += status_h + b.s(4);
        let ocr_install =
            b.add("BUTTON", install_button_label(has_vietnamese), WS_TABSTOP | BS_PUSHBUTTON, 0, ID_OCR_INSTALL, 26, b.y, 240, b.s(28));
        let ocr_progress = b.add("STATIC", "", SS_NOPREFIX, 0, ID_HINT, 278, b.y + b.s(5), COLUMN_WIDTH - 52 - 252, b.s(20));
        b.y += b.s(28) + b.s(10);
        b.group("Dịch chữ trong ảnh (OCR)", top);
        let left_bottom = b.y;

        // --- Right column ---
        b.column = RIGHT_COLUMN;
        b.y = b.s(12);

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
        let note_h = super::text_size(b.font, note_text, Some(b.s(COLUMN_WIDTH - 52))).1;
        let engine_note = b.add("STATIC", note_text, SS_NOPREFIX, 0, ID_HINT, 26, b.y, COLUMN_WIDTH - 52, note_h + b.s(4));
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

        // --- Buttons, under the longer column ---
        b.column = 0;
        b.y = b.y.max(left_bottom) + b.s(4);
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
            ocr_hotkey,
            ocr_status,
            ocr_install,
            ocr_progress,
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
        // An install started from an earlier Settings window may still run.
        INSTALL_WINDOW.store(hwnd as isize, Ordering::Release);
        {
            let mut state = install_state();
            if state.running {
                unsafe {
                    EnableWindow(ocr_install, 0);
                }
                set_window_text(ocr_progress, &state.step);
            } else {
                state.result = None; // finished while no window was open: the status above shows it
            }
        }
        Rc::new(Settings { hwnd, c, _font: font, accepted: Cell::new(false) })
    }

    /// Asks before installing the Tesseract add-on, then installs it on a
    /// worker thread that reports through WM_INSTALL_*.
    fn start_install(&self) {
        use ocr::install;
        let dir = install::install_dir();
        let question = match install::local_package() {
            Some(zip) => format!(
                "Cài Tesseract từ\n{}\nvào thư mục\n{}?\n\nTesseract giúp đọc chữ tiếng Việt trong ảnh. \
                 Không cần quyền Administrator. Muốn gỡ thì xóa thư mục đó.",
                zip.display(),
                dir.display()
            ),
            None => format!(
                "Tải gói Tesseract (khoảng 25 MB) từ trang phát hành của {} trên GitHub và cài vào thư mục\n{}?\n\n\
                 Tesseract giúp đọc chữ tiếng Việt trong ảnh. Không cần quyền Administrator. \
                 Muốn gỡ thì xóa thư mục đó.",
                crate::APP_NAME,
                dir.display()
            ),
        };
        if message_box(self.hwnd, &question, crate::APP_NAME, MB_YESNO | MB_ICONQUESTION) != IDYES {
            return;
        }
        {
            let mut state = install_state();
            if state.running {
                return;
            }
            state.running = true;
            state.step = "Đang chuẩn bị...".to_string();
            state.result = None;
            set_window_text(self.c.ocr_progress, &state.step);
        }
        unsafe {
            EnableWindow(self.c.ocr_install, 0);
        }
        crate::log_info!("Installing the Tesseract add-on into {}", dir.display());
        std::thread::spawn(|| {
            let result = install::install(&|step| {
                install_state().step = step_text(&step);
                notify_install_window(WM_INSTALL_PROGRESS);
            });
            if let Err(e) = &result {
                crate::log_warn!("Tesseract install failed: {e}");
            }
            {
                let mut state = install_state();
                state.running = false;
                state.result = Some(result);
            }
            notify_install_window(WM_INSTALL_DONE);
        });
    }

    fn on_install_progress(&self) {
        set_window_text(self.c.ocr_progress, &install_state().step);
    }

    fn on_install_done(&self, app: &App) {
        let Some(result) = install_state().result.take() else {
            return;
        };
        unsafe {
            EnableWindow(self.c.ocr_install, 1);
        }
        match result {
            Ok(dir) => {
                let (engines, has_vietnamese) = describe_ocr(&app.config.borrow().tesseract_path);
                set_window_text(self.c.ocr_status, &engines);
                set_window_text(self.c.ocr_install, install_button_label(has_vietnamese));
                set_window_text(self.c.ocr_progress, "Đã cài xong.");
                let mut text = format!("Đã cài Tesseract vào\n{}\n\nGiờ TusTran đọc được chữ tiếng Việt trong ảnh.", dir.display());
                if !has_vietnamese {
                    // A configured tesseract_path wins over the add-on.
                    text += "\n\nLưu ý: config.json đang chỉ tới một Tesseract khác (tesseract_path). \
                             Xóa giá trị đó để dùng bản vừa cài.";
                }
                message_box(self.hwnd, &text, crate::APP_NAME, MB_OK | MB_ICONINFORMATION);
            }
            Err(e) => {
                set_window_text(self.c.ocr_progress, "Chưa cài được.");
                self.warn(&e);
            }
        }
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
        let ocr_hotkey = match Self::read_hotkey(c.ocr_hotkey) {
            Some(Ok(hk)) => Some(hk),
            Some(Err(e)) => return self.warn(&format!("Phím tắt dịch chữ trong ảnh không hợp lệ: {e}")),
            None => None,
        };
        let keys: Vec<(u32, u32)> =
            [Some(&hotkey), toggle.as_ref(), ocr_hotkey.as_ref()].into_iter().flatten().map(|h| (h.modifiers, h.vk)).collect();
        if (1..keys.len()).any(|i| keys[..i].contains(&keys[i])) {
            return self.warn("Các phím tắt phải khác nhau.");
        }
        let failed = app.register_hotkeys(&[
            (hotkey::SLOT_TRANSLATE, Some(&hotkey)),
            (hotkey::SLOT_TOGGLE, toggle.as_ref()),
            (hotkey::SLOT_OCR, ocr_hotkey.as_ref()),
        ]);
        if !failed.is_empty() {
            return self.warn(&format!("{} đang được ứng dụng khác dùng. Hãy chọn tổ hợp khác.", failed.join(", ")));
        }

        let defaults = Config::default();
        let updated = {
            let mut cfg = app.config.borrow_mut();
            cfg.hotkey = hotkey.text.clone();
            cfg.toggle_hotkey = toggle.map(|t| t.text).unwrap_or_default();
            cfg.ocr_hotkey = ocr_hotkey.map(|t| t.text).unwrap_or_default();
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
                (ID_OCR_INSTALL, BN_CLICKED) => settings.start_install(),
                _ => {}
            }
            0
        }
        WM_INSTALL_PROGRESS => {
            settings.on_install_progress();
            0
        }
        WM_INSTALL_DONE => {
            settings.on_install_done(&app);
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
            let _ = INSTALL_WINDOW.compare_exchange(hwnd as isize, 0, Ordering::AcqRel, Ordering::Acquire);
            app::post_message(app::WM_APP_SETTINGS_CLOSED, settings.accepted.get() as usize, 0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
