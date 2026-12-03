//! Wires everything together: hidden main window (tray + messages from worker
//! threads), hotkeys, auto mode, popup, settings and the message loop.

use std::cell::{Cell, RefCell};
use std::ptr::{null, null_mut};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

use crate::autoselect::MouseWatcher;
use crate::config::{app_data_dir, default_config_path, Config, DEFAULT_HOTKEY, DEFAULT_TOGGLE_HOTKEY};
use crate::hotkey::{self, Hotkey, HotkeyThread, SLOT_TOGGLE, SLOT_TRANSLATE};
use crate::icon::AppIcons;
use crate::translator::{Outcome, TranslationService};
use crate::ui;
use crate::ui::popup::Popup;
use crate::ui::settings::Settings;
use crate::ui::toast::Toast;
use crate::ui::tray::{self, MenuItem, Tray};
use crate::win32::*;
use crate::APP_NAME;

// Messages posted to the hidden main window.
pub const WM_APP_TRAY: u32 = WM_APP + 10;
/// wParam = Origin, lParam = Box<Option<String>> (captured text).
pub const WM_APP_CAPTURED: u32 = WM_APP + 11;
pub const WM_APP_TOGGLE_AUTO: u32 = WM_APP + 12;
pub const WM_APP_OUTSIDE_CLICK: u32 = WM_APP + 13;
/// wParam = request id, lParam = Box<Outcome>.
pub const WM_APP_TRANSLATED: u32 = WM_APP + 14;
pub const WM_APP_OPEN_SETTINGS: u32 = WM_APP + 15;
/// wParam = 1 if saved.
pub const WM_APP_SETTINGS_CLOSED: u32 = WM_APP + 16;

const MAIN_CLASS: &str = "TusTranMain";

const CMD_OPEN: usize = 1;
const CMD_AUTO: usize = 2;
const CMD_PAUSE: usize = 3;
const CMD_SETTINGS: usize = 4;
const CMD_FOLDER: usize = 5;
const CMD_QUIT: usize = 6;

/// What opened the popup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Hotkey = 0,
    Auto = 1,
    Manual = 2,
}

impl Origin {
    fn from_wparam(value: WPARAM) -> Origin {
        match value {
            0 => Origin::Hotkey,
            1 => Origin::Auto,
            _ => Origin::Manual,
        }
    }
}

static MAIN_HWND: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    static APP: RefCell<Option<Rc<App>>> = const { RefCell::new(None) };
    static POPUP_HWND: Cell<HWND> = const { Cell::new(null_mut()) };
    static SETTINGS_HWND: Cell<HWND> = const { Cell::new(null_mut()) };
}

/// The app, from the UI thread (None during start-up and shutdown).
pub fn try_app() -> Option<Rc<App>> {
    APP.with(|a| a.try_borrow().ok().and_then(|a| a.clone()))
}

/// Posts a message to the main window; safe from any thread.
pub fn post_message(msg: u32, wparam: WPARAM, lparam: LPARAM) -> bool {
    let hwnd = MAIN_HWND.load(Ordering::SeqCst) as HWND;
    !hwnd.is_null() && unsafe { PostMessageW(hwnd, msg, wparam, lparam) } != 0
}

pub fn post_captured(text: Option<String>, origin: Origin) {
    let boxed = Box::into_raw(Box::new(text));
    if !post_message(WM_APP_CAPTURED, origin as usize, boxed as LPARAM) {
        drop(unsafe { Box::from_raw(boxed) });
    }
}

pub fn post_translated(request_id: u64, outcome: Outcome) {
    let boxed = Box::into_raw(Box::new(outcome));
    if !post_message(WM_APP_TRANSLATED, request_id as usize, boxed as LPARAM) {
        drop(unsafe { Box::from_raw(boxed) });
    }
}

pub struct App {
    main_hwnd: HWND,
    pub config: Rc<RefCell<Config>>,
    restore_clipboard: Arc<AtomicBool>,
    pub popup: Rc<Popup>,
    service: Rc<TranslationService>,
    pub toast: Toast,
    tray: Tray,
    icons: AppIcons,
    hotkeys: RefCell<Option<HotkeyThread>>,
    watcher: RefCell<Option<MouseWatcher>>,
    paused: Cell<bool>,
    pub settings: RefCell<Option<Rc<Settings>>>,
    taskbar_created: u32,
}

impl App {
    fn start(&self, show_welcome: bool) {
        self.tray.add(self.icons.small, APP_NAME);
        *self.hotkeys.borrow_mut() = HotkeyThread::start(self.restore_clipboard.clone());
        if self.hotkeys.borrow().is_none() {
            crate::log_error!("Hotkey thread did not start");
        }
        let failed = self.apply_hotkeys();
        self.apply_auto_mode();
        self.refresh_tray();
        if !failed.is_empty() {
            self.warn_hotkeys_failed(&failed);
        } else if show_welcome {
            self.tray.notify(APP_NAME, &self.welcome_text(), false);
        }
    }

    fn shutdown(&self) {
        *self.watcher.borrow_mut() = None; // removes the mouse hook
        if let Some(mut hotkeys) = self.hotkeys.borrow_mut().take() {
            hotkeys.stop();
        }
        self.tray.remove();
    }

    fn welcome_text(&self) -> String {
        let cfg = self.config.borrow();
        let mut text = if cfg.auto_translate {
            "Tự động dịch đang BẬT: bôi đen text là dịch.".to_string()
        } else {
            format!("Bôi đen text rồi bấm {} để dịch.", cfg.hotkey)
        };
        if !cfg.toggle_hotkey.is_empty() {
            text += &format!("\n{}: bật/tắt tự động dịch.", cfg.toggle_hotkey);
        }
        text
    }

    // ---- hotkeys --------------------------------------------------------

    /// The configured hotkey for `slot`; an invalid value is reset to the default.
    fn configured_hotkey(&self, slot: i32) -> Option<Hotkey> {
        let (text, default) = {
            let cfg = self.config.borrow();
            if slot == SLOT_TRANSLATE {
                (cfg.hotkey.clone(), DEFAULT_HOTKEY)
            } else {
                (cfg.toggle_hotkey.clone(), DEFAULT_TOGGLE_HOTKEY)
            }
        };
        if text.is_empty() {
            return None;
        }
        match hotkey::parse_hotkey(&text) {
            Ok(hk) => Some(hk),
            Err(_) => {
                crate::log_warn!("Invalid hotkey {text:?} in config, using {default}");
                let mut cfg = self.config.borrow_mut();
                if slot == SLOT_TRANSLATE {
                    cfg.hotkey = default.into();
                } else {
                    cfg.toggle_hotkey = default.into();
                }
                hotkey::parse_hotkey(default).ok()
            }
        }
    }

    /// Registers hotkeys per slot (None = unregister). Returns those that failed.
    pub fn register_hotkeys(&self, list: &[(i32, Option<&Hotkey>)]) -> Vec<String> {
        let hotkeys = self.hotkeys.borrow();
        let mut failed = Vec::new();
        for (slot, hotkey) in list {
            let ok = hotkeys.as_ref().is_some_and(|thread| thread.set_hotkey(*slot, *hotkey));
            if let (false, Some(hotkey)) = (ok, hotkey) {
                failed.push(hotkey.text.clone());
            }
        }
        failed
    }

    fn apply_hotkeys(&self) -> Vec<String> {
        if self.paused.get() {
            self.register_hotkeys(&[(SLOT_TRANSLATE, None), (SLOT_TOGGLE, None)]);
            return Vec::new();
        }
        let translate = self.configured_hotkey(SLOT_TRANSLATE);
        let toggle = self.configured_hotkey(SLOT_TOGGLE);
        self.register_hotkeys(&[(SLOT_TRANSLATE, translate.as_ref()), (SLOT_TOGGLE, toggle.as_ref())])
    }

    fn warn_hotkeys_failed(&self, failed: &[String]) {
        self.tray.notify(
            APP_NAME,
            &format!(
                "Không đăng ký được phím tắt {} (có thể ứng dụng khác đang dùng). Vào Cài đặt để đổi phím khác.",
                failed.join(", ")
            ),
            true,
        );
    }

    // ---- auto mode ------------------------------------------------------

    fn apply_auto_mode(&self) {
        let wanted = self.config.borrow().auto_translate && !self.paused.get() && self.settings.borrow().is_none();
        let mut watcher = self.watcher.borrow_mut();
        if !wanted {
            *watcher = None; // dropping it removes the hook
            return;
        }
        if watcher.is_none() {
            let capture_thread = self.hotkeys.borrow().as_ref().map(HotkeyThread::thread_id);
            *watcher = capture_thread.and_then(MouseWatcher::start);
            if watcher.is_none() {
                self.tray.notify(APP_NAME, "Không bật được chế độ tự động dịch (không cài được mouse hook).", true);
            }
        }
    }

    fn set_auto_mode(&self, enabled: bool) {
        let (hotkey, saved) = {
            let mut cfg = self.config.borrow_mut();
            cfg.auto_translate = enabled;
            (cfg.hotkey.clone(), cfg.save(&default_config_path()))
        };
        if let Err(e) = saved {
            crate::log_error!("Cannot save config: {e}");
        }
        self.apply_auto_mode();
        self.refresh_tray();
        crate::log_info!("Auto mode {}", if enabled { "on" } else { "off" });
        let mut message = if enabled {
            "Tự động dịch: BẬT\nBôi đen text là dịch ngay".to_string()
        } else {
            format!("Tự động dịch: TẮT\nBôi đen rồi bấm {hotkey} để dịch")
        };
        if self.paused.get() {
            message += "\n(Đang tạm tắt toàn bộ ở menu icon)";
        }
        self.toast.show_message(&message, 1800);
    }

    fn set_paused(&self, paused: bool) {
        self.paused.set(paused);
        let failed = self.apply_hotkeys();
        self.apply_auto_mode();
        self.refresh_tray();
        if !failed.is_empty() {
            self.warn_hotkeys_failed(&failed);
        }
    }

    fn on_captured(&self, text: Option<String>, origin: Origin) {
        if origin == Origin::Auto && (self.paused.get() || !self.config.borrow().auto_translate) {
            return; // the mode was switched off while a capture was in flight
        }
        self.popup.show_with_text(text, origin);
    }

    // ---- tray -----------------------------------------------------------

    fn refresh_tray(&self) {
        let cfg = self.config.borrow();
        let auto_active = cfg.auto_translate && !self.paused.get();
        let toggle = if cfg.toggle_hotkey.is_empty() { String::new() } else { format!(" ({})", cfg.toggle_hotkey) };
        let portable = if crate::config::is_portable() { " (portable)" } else { "" };
        let mut tip = format!("{APP_NAME} {}{portable}", env!("CARGO_PKG_VERSION"));
        if self.paused.get() {
            tip += "\nĐang tạm tắt";
        } else {
            tip += &format!(
                "\nTự động dịch: {}{toggle}\nPhím tắt dịch: {}",
                if auto_active { "BẬT" } else { "TẮT" },
                cfg.hotkey
            );
        }
        self.tray.update(if auto_active { self.icons.small_auto } else { self.icons.small }, &tip);
    }

    fn show_menu(&self) {
        let (auto, toggle) = {
            let cfg = self.config.borrow();
            (cfg.auto_translate, cfg.toggle_hotkey.clone())
        };
        let auto_text = if toggle.is_empty() {
            "Tự động dịch khi bôi đen".to_string()
        } else {
            format!("Tự động dịch khi bôi đen ({toggle})")
        };
        fn item(id: usize, text: &str, checked: bool) -> Option<MenuItem<'_>> {
            Some(MenuItem { id, text, checked })
        }
        let items = [
            item(CMD_OPEN, "Mở cửa sổ dịch", false),
            None,
            item(CMD_AUTO, &auto_text, auto),
            item(CMD_PAUSE, "Tạm tắt toàn bộ (phím tắt và tự động dịch)", self.paused.get()),
            None,
            item(CMD_SETTINGS, "Cài đặt…", false),
            item(CMD_FOLDER, "Mở thư mục cấu hình và log", false),
            None,
            item(CMD_QUIT, "Thoát", false),
        ];
        match tray::show_menu(self.main_hwnd, &items) {
            CMD_OPEN => self.popup.show_with_text(None, Origin::Manual),
            CMD_AUTO => self.set_auto_mode(!auto),
            CMD_PAUSE => self.set_paused(!self.paused.get()),
            CMD_SETTINGS => self.open_settings(),
            CMD_FOLDER => {
                let dir = app_data_dir();
                let _ = std::fs::create_dir_all(&dir);
                let (verb, path) = (wide("open"), wide(&dir.display().to_string()));
                unsafe {
                    ShellExecuteW(null_mut(), verb.as_ptr(), path.as_ptr(), null(), null(), SW_SHOWNORMAL);
                }
            }
            CMD_QUIT => unsafe { PostQuitMessage(0) },
            _ => {}
        }
    }

    // ---- settings -------------------------------------------------------

    fn open_settings(&self) {
        if let Some(hwnd) = self.settings.borrow().as_ref().map(|s| s.hwnd) {
            force_foreground(hwnd);
            return;
        }
        // Free the hotkeys and the mouse hook while the window is open, so the
        // hotkey boxes can record the current hotkeys.
        self.register_hotkeys(&[(SLOT_TRANSLATE, None), (SLOT_TOGGLE, None)]);
        *self.watcher.borrow_mut() = None;
        let config = self.config.borrow().clone();
        let settings = Settings::open(&config, self.icons.small, self.icons.big);
        SETTINGS_HWND.with(|h| h.set(settings.hwnd));
        *self.settings.borrow_mut() = Some(settings);
    }

    fn on_settings_closed(&self, saved: bool) {
        *self.settings.borrow_mut() = None;
        SETTINGS_HWND.with(|h| h.set(null_mut()));
        if saved {
            let config = self.config.borrow().clone();
            self.restore_clipboard.store(config.restore_clipboard, Ordering::Relaxed);
            self.service.reload(&config);
            self.popup.apply_config();
        }
        let failed = self.apply_hotkeys();
        self.apply_auto_mode();
        self.refresh_tray();
        if !failed.is_empty() {
            self.warn_hotkeys_failed(&failed);
        }
    }
}

unsafe extern "system" fn main_wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let Some(app) = try_app() else {
        // Free payloads that arrive while starting or shutting down.
        match msg {
            WM_APP_CAPTURED => drop(Box::from_raw(lparam as *mut Option<String>)),
            WM_APP_TRANSLATED => drop(Box::from_raw(lparam as *mut Outcome)),
            _ => {}
        }
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };
    if msg == app.taskbar_created && msg != 0 {
        // Explorer restarted: the tray icon must be added again.
        app.tray.add(app.icons.small, APP_NAME);
        app.refresh_tray();
        return 0;
    }
    match msg {
        WM_APP_TRAY => {
            let event = loword(lparam as usize);
            if event == NIN_SELECT || event == NIN_KEYSELECT {
                app.popup.show_with_text(None, Origin::Manual);
            } else if event as u32 == WM_CONTEXTMENU {
                app.show_menu();
            }
            0
        }
        WM_APP_CAPTURED => {
            let text = *Box::from_raw(lparam as *mut Option<String>);
            app.on_captured(text, Origin::from_wparam(wparam));
            0
        }
        WM_APP_TOGGLE_AUTO => {
            let enabled = !app.config.borrow().auto_translate;
            app.set_auto_mode(enabled);
            0
        }
        WM_APP_OUTSIDE_CLICK => {
            app.popup.hide_on_outside_click();
            0
        }
        WM_APP_TRANSLATED => {
            let outcome = *Box::from_raw(lparam as *mut Outcome);
            app.popup.on_translated(wparam as u64, outcome);
            0
        }
        WM_APP_OPEN_SETTINGS => {
            app.open_settings();
            0
        }
        WM_APP_SETTINGS_CLOSED => {
            app.on_settings_closed(wparam != 0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// Keyboard handling before dispatch: Esc closes the popup; Tab/Enter/Esc
/// work as in dialogs for the popup and the settings window.
fn pre_translate(msg: &mut MSG) -> bool {
    unsafe {
        let popup = POPUP_HWND.with(Cell::get);
        if !popup.is_null() && (msg.hwnd == popup || IsChild(popup, msg.hwnd) != 0) {
            if msg.message == WM_KEYDOWN && msg.wParam == VK_ESCAPE as usize {
                if let Some(app) = try_app() {
                    app.popup.hide();
                }
                return true;
            }
            if IsDialogMessageW(popup, msg) != 0 {
                return true;
            }
        }
        let settings = SETTINGS_HWND.with(Cell::get);
        !settings.is_null() && IsDialogMessageW(settings, msg) != 0
    }
}

pub fn run(autostart: bool) -> i32 {
    unsafe {
        let icc = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_STANDARD_CLASSES | ICC_WIN95_CLASSES | ICC_HOTKEY_CLASS,
        };
        InitCommonControlsEx(&icc);
    }
    if !acquire_single_instance("Local\\TusTran-SingleInstance") {
        message_box(
            null_mut(),
            &format!("{APP_NAME} đang chạy rồi. Xem icon 文 ở khay hệ thống (góc phải thanh taskbar)."),
            APP_NAME,
            MB_OK | MB_ICONINFORMATION,
        );
        return 0;
    }
    crate::log_info!(
        "Starting {APP_NAME} {} (Rust{}), settings in {}",
        env!("CARGO_PKG_VERSION"),
        if crate::config::is_portable() { ", portable" } else { "" },
        app_data_dir().display()
    );

    let icons = AppIcons::new();
    ui::register_class(MAIN_CLASS, Some(main_wndproc), 0, null_mut(), icons.big, icons.small);
    ui::register_class(ui::popup::CLASS, Some(ui::popup::wndproc), CS_DROPSHADOW, null_mut(), icons.big, icons.small);
    ui::register_class(
        ui::settings::CLASS,
        Some(ui::settings::wndproc),
        0,
        (COLOR_BTNFACE + 1) as usize as HBRUSH,
        icons.big,
        icons.small,
    );
    ui::register_class(ui::toast::CLASS, Some(ui::toast::wndproc), 0, null_mut(), null_mut(), null_mut());

    let (class, title) = (wide(MAIN_CLASS), wide(APP_NAME));
    let main_hwnd = unsafe {
        CreateWindowExW(0, class.as_ptr(), title.as_ptr(), WS_OVERLAPPED, 0, 0, 0, 0, null_mut(), null_mut(), hinstance(), null())
    };
    MAIN_HWND.store(main_hwnd as usize, Ordering::SeqCst);
    let taskbar_created = unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) };

    let config = Config::load(&default_config_path());
    let restore_clipboard = Arc::new(AtomicBool::new(config.restore_clipboard));
    let service = Rc::new(TranslationService::new(&config));
    let config = Rc::new(RefCell::new(config));
    let popup = Popup::create(config.clone(), service.clone());
    let app = Rc::new(App {
        main_hwnd,
        config,
        restore_clipboard,
        popup,
        service,
        toast: Toast::create(),
        tray: Tray::new(main_hwnd, WM_APP_TRAY),
        icons,
        hotkeys: RefCell::new(None),
        watcher: RefCell::new(None),
        paused: Cell::new(false),
        settings: RefCell::new(None),
        taskbar_created,
    });
    APP.with(|a| *a.borrow_mut() = Some(app.clone()));
    POPUP_HWND.with(|h| h.set(app.popup.hwnd));
    app.start(!autostart);

    let mut msg: MSG = zeroed();
    while unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) } > 0 {
        if pre_translate(&mut msg) {
            continue;
        }
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    app.shutdown();
    APP.with(|a| a.borrow_mut().take());
    MAIN_HWND.store(0, Ordering::SeqCst);
    crate::log_info!("Exit");
    0
}
