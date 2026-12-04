//! Win32 declarations used by the app (only what we need), plus small helpers.
//!
//! Functions are linked through the `windows-targets` import libraries, which
//! work with both the MSVC and the GNU toolchains.
#![allow(non_snake_case, non_camel_case_types, clippy::upper_case_acronyms, dead_code)]

use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

// ---------------------------------------------------------------- types

pub type HANDLE = *mut c_void;
pub type HWND = HANDLE;
pub type HINSTANCE = HANDLE;
pub type HMODULE = HANDLE;
pub type HMENU = HANDLE;
pub type HICON = HANDLE;
pub type HCURSOR = HANDLE;
pub type HBRUSH = HANDLE;
pub type HFONT = HANDLE;
pub type HDC = HANDLE;
pub type HBITMAP = HANDLE;
pub type HGDIOBJ = HANDLE;
pub type HMONITOR = HANDLE;
pub type HHOOK = HANDLE;
pub type HKEY = HANDLE;
pub type HRGN = HANDLE;
pub type HGLOBAL = HANDLE;
pub type HINTERNET = HANDLE;
pub type BOOL = i32;
pub type WPARAM = usize;
pub type LPARAM = isize;
pub type LRESULT = isize;
pub type PCWSTR = *const u16;
pub type PWSTR = *mut u16;
pub type COLORREF = u32;
pub type HRESULT = i32;
pub type WNDPROC = Option<unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT>;
pub type HOOKPROC = Option<unsafe extern "system" fn(i32, WPARAM, LPARAM) -> LRESULT>;

// ---------------------------------------------------------------- messages

pub const WM_NULL: u32 = 0x0000;
pub const WM_CREATE: u32 = 0x0001;
pub const WM_DESTROY: u32 = 0x0002;
pub const WM_ACTIVATE: u32 = 0x0006;
pub const WM_PAINT: u32 = 0x000F;
pub const WM_CLOSE: u32 = 0x0010;
pub const WM_QUIT: u32 = 0x0012;
pub const WM_ERASEBKGND: u32 = 0x0014;
pub const WM_SETCURSOR: u32 = 0x0020;
pub const WM_SETFONT: u32 = 0x0030;
pub const WM_CONTEXTMENU: u32 = 0x007B;
pub const WM_SETICON: u32 = 0x0080;
pub const WM_NCHITTEST: u32 = 0x0084;
pub const WM_KEYDOWN: u32 = 0x0100;
pub const WM_COMMAND: u32 = 0x0111;
pub const WM_TIMER: u32 = 0x0113;
pub const WM_CTLCOLOREDIT: u32 = 0x0133;
pub const WM_CTLCOLORBTN: u32 = 0x0135;
pub const WM_CTLCOLORSTATIC: u32 = 0x0138;
pub const WM_MOUSEMOVE: u32 = 0x0200;
pub const WM_LBUTTONDOWN: u32 = 0x0201;
pub const WM_LBUTTONUP: u32 = 0x0202;
pub const WM_RBUTTONDOWN: u32 = 0x0204;
pub const WM_CAPTURECHANGED: u32 = 0x0215;
pub const WM_DPICHANGED: u32 = 0x02E0;
pub const WM_HOTKEY: u32 = 0x0312;
pub const WM_USER: u32 = 0x0400;
pub const WM_APP: u32 = 0x8000;
pub const WA_INACTIVE: u16 = 0;

pub const PM_NOREMOVE: u32 = 0x0000;
pub const QS_SENDMESSAGE: u32 = 0x0040;
pub const PM_QS_SENDMESSAGE: u32 = QS_SENDMESSAGE << 16;

// ---------------------------------------------------------------- window styles

pub const WS_OVERLAPPED: u32 = 0x0000_0000;
pub const WS_POPUP: u32 = 0x8000_0000;
pub const WS_CHILD: u32 = 0x4000_0000;
pub const WS_VISIBLE: u32 = 0x1000_0000;
pub const WS_CLIPSIBLINGS: u32 = 0x0400_0000;
pub const WS_CLIPCHILDREN: u32 = 0x0200_0000;
pub const WS_CAPTION: u32 = 0x00C0_0000;
pub const WS_BORDER: u32 = 0x0080_0000;
pub const WS_SYSMENU: u32 = 0x0008_0000;
pub const WS_VSCROLL: u32 = 0x0020_0000;
pub const WS_GROUP: u32 = 0x0002_0000;
pub const WS_TABSTOP: u32 = 0x0001_0000;

pub const WS_EX_TOPMOST: u32 = 0x0000_0008;
pub const WS_EX_TRANSPARENT: u32 = 0x0000_0020;
pub const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
pub const WS_EX_CLIENTEDGE: u32 = 0x0000_0200;
pub const WS_EX_CONTROLPARENT: u32 = 0x0001_0000;
pub const WS_EX_LAYERED: u32 = 0x0008_0000;
pub const WS_EX_NOACTIVATE: u32 = 0x0800_0000;

pub const CS_VREDRAW: u32 = 0x0001;
pub const CS_HREDRAW: u32 = 0x0002;
pub const CS_DROPSHADOW: u32 = 0x0002_0000;

pub const GWL_STYLE: i32 = -16;
pub const GWLP_ID: i32 = -12;

// ---------------------------------------------------------------- controls

pub const ES_MULTILINE: u32 = 0x0004;
pub const ES_AUTOVSCROLL: u32 = 0x0040;
pub const ES_AUTOHSCROLL: u32 = 0x0080;
pub const ES_READONLY: u32 = 0x0800;
pub const ES_WANTRETURN: u32 = 0x1000;
pub const ES_NUMBER: u32 = 0x2000;
pub const EN_CHANGE: u16 = 0x0300;
pub const EM_GETLINECOUNT: u32 = 0x00BA;
pub const EM_SETLIMITTEXT: u32 = 0x00C5;
pub const EM_SETMARGINS: u32 = 0x00D3;
pub const EC_LEFTMARGIN: usize = 0x0001;
pub const EC_RIGHTMARGIN: usize = 0x0002;

pub const BS_PUSHBUTTON: u32 = 0x0000;
pub const BS_DEFPUSHBUTTON: u32 = 0x0001;
pub const BS_AUTOCHECKBOX: u32 = 0x0003;
pub const BS_GROUPBOX: u32 = 0x0007;
pub const BS_PUSHLIKE: u32 = 0x1000;
pub const BN_CLICKED: u16 = 0;
pub const BM_GETCHECK: u32 = 0x00F0;
pub const BM_SETCHECK: u32 = 0x00F1;
pub const BST_UNCHECKED: usize = 0;
pub const BST_CHECKED: usize = 1;

pub const CBS_DROPDOWNLIST: u32 = 0x0003;
pub const CB_ADDSTRING: u32 = 0x0143;
pub const CB_GETCURSEL: u32 = 0x0147;
pub const CB_RESETCONTENT: u32 = 0x014B;
pub const CB_SETCURSEL: u32 = 0x014E;
pub const CB_GETDROPPEDSTATE: u32 = 0x0157;
pub const CBN_SELCHANGE: u16 = 1;

pub const SS_LEFT: u32 = 0x0000;
pub const SS_NOPREFIX: u32 = 0x0080;

pub const HKM_SETHOTKEY: u32 = WM_USER + 1;
pub const HKM_GETHOTKEY: u32 = WM_USER + 2;
pub const HOTKEYF_SHIFT: u8 = 0x01;
pub const HOTKEYF_CONTROL: u8 = 0x02;
pub const HOTKEYF_ALT: u8 = 0x04;
pub const HOTKEYF_EXT: u8 = 0x08;

pub const ICC_WIN95_CLASSES: u32 = 0x0000_00FF;
pub const ICC_HOTKEY_CLASS: u32 = 0x0000_0040;
pub const ICC_STANDARD_CLASSES: u32 = 0x0000_4000;

pub const IDOK: i32 = 1;
pub const IDCANCEL: i32 = 2;

// ---------------------------------------------------------------- window management

pub const SW_HIDE: i32 = 0;
pub const SW_SHOWNORMAL: i32 = 1;
pub const SW_SHOWNOACTIVATE: i32 = 4;
pub const SW_SHOW: i32 = 5;

pub const SWP_NOSIZE: u32 = 0x0001;
pub const SWP_NOMOVE: u32 = 0x0002;
pub const SWP_NOZORDER: u32 = 0x0004;
pub const SWP_NOACTIVATE: u32 = 0x0010;
pub const SWP_FRAMECHANGED: u32 = 0x0020;
pub const SWP_SHOWWINDOW: u32 = 0x0040;

pub const HWND_TOPMOST: HWND = -1isize as HWND;
pub const HWND_MESSAGE: HWND = -3isize as HWND;

pub const HTTRANSPARENT: LRESULT = -1;
pub const HTCLIENT: LRESULT = 1;
pub const HTCAPTION: LRESULT = 2;

pub const GA_ROOT: u32 = 2;
pub const MONITOR_DEFAULTTONEAREST: u32 = 2;
pub const MDT_EFFECTIVE_DPI: i32 = 0;

pub const SM_CXICON: i32 = 11;
pub const SM_CXDOUBLECLK: i32 = 36;
pub const SM_CYDOUBLECLK: i32 = 37;
pub const SM_CXEDGE: i32 = 45;
pub const SM_CYEDGE: i32 = 46;
pub const SM_CXSMICON: i32 = 49;
pub const SM_XVIRTUALSCREEN: i32 = 76;
pub const SM_YVIRTUALSCREEN: i32 = 77;
pub const SM_CXVIRTUALSCREEN: i32 = 78;
pub const SM_CYVIRTUALSCREEN: i32 = 79;

pub const IDC_ARROW: PCWSTR = 32512usize as PCWSTR;
pub const IDC_CROSS: PCWSTR = 32515usize as PCWSTR;

pub const ICON_SMALL: usize = 0;
pub const ICON_BIG: usize = 1;

pub const COLOR_BTNFACE: i32 = 15;

pub const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
pub const DWMWCP_ROUND: u32 = 2;

pub const LWA_ALPHA: u32 = 0x0000_0002;

pub const MB_OK: u32 = 0x0000;
pub const MB_YESNO: u32 = 0x0004;
pub const MB_ICONQUESTION: u32 = 0x0020;
pub const IDYES: i32 = 6;
pub const MB_ICONWARNING: u32 = 0x0030;
pub const MB_ICONINFORMATION: u32 = 0x0040;
pub const MB_SETFOREGROUND: u32 = 0x0001_0000;
pub const MB_TOPMOST: u32 = 0x0004_0000;

pub const MF_STRING: u32 = 0x0000;
pub const MF_CHECKED: u32 = 0x0008;
pub const MF_SEPARATOR: u32 = 0x0800;
pub const TPM_RIGHTBUTTON: u32 = 0x0002;
pub const TPM_NONOTIFY: u32 = 0x0080;
pub const TPM_RETURNCMD: u32 = 0x0100;

// ---------------------------------------------------------------- GDI

pub const FW_NORMAL: i32 = 400;
pub const FW_SEMIBOLD: i32 = 600;
pub const FW_BOLD: i32 = 700;
pub const DEFAULT_CHARSET: u32 = 1;
pub const OUT_DEFAULT_PRECIS: u32 = 0;
pub const CLIP_DEFAULT_PRECIS: u32 = 0;
pub const ANTIALIASED_QUALITY: u32 = 4;
pub const CLEARTYPE_QUALITY: u32 = 5;
pub const DEFAULT_PITCH: u32 = 0;
pub const TRANSPARENT: i32 = 1;
pub const DIB_RGB_COLORS: u32 = 0;
pub const BI_RGB: u32 = 0;
pub const SRCCOPY: u32 = 0x00CC_0020;
/// Also captures layered windows (other apps' overlays) in screenshots.
pub const CAPTUREBLT: u32 = 0x4000_0000;

pub const DT_CENTER: u32 = 0x0001;
pub const DT_VCENTER: u32 = 0x0004;
pub const DT_WORDBREAK: u32 = 0x0010;
pub const DT_SINGLELINE: u32 = 0x0020;
pub const DT_CALCRECT: u32 = 0x0400;
pub const DT_NOPREFIX: u32 = 0x0800;
pub const DT_EDITCONTROL: u32 = 0x2000;

// ---------------------------------------------------------------- tray

pub const NIM_ADD: u32 = 0x0000_0000;
pub const NIM_MODIFY: u32 = 0x0000_0001;
pub const NIM_DELETE: u32 = 0x0000_0002;
pub const NIM_SETVERSION: u32 = 0x0000_0004;
pub const NIF_MESSAGE: u32 = 0x0000_0001;
pub const NIF_ICON: u32 = 0x0000_0002;
pub const NIF_TIP: u32 = 0x0000_0004;
pub const NIF_INFO: u32 = 0x0000_0010;
pub const NIF_SHOWTIP: u32 = 0x0000_0080;
pub const NIIF_INFO: u32 = 0x0000_0001;
pub const NIIF_WARNING: u32 = 0x0000_0002;
pub const NOTIFYICON_VERSION_4: u32 = 4;
pub const NIN_SELECT: u16 = 0x0400;
pub const NIN_KEYSELECT: u16 = 0x0401;

// ---------------------------------------------------------------- input

pub const INPUT_MOUSE: u32 = 0;
pub const INPUT_KEYBOARD: u32 = 1;
pub const KEYEVENTF_EXTENDEDKEY: u32 = 0x0001;
pub const KEYEVENTF_KEYUP: u32 = 0x0002;
pub const MAPVK_VK_TO_VSC: u32 = 0;

pub const MOD_ALT: u32 = 0x0001;
pub const MOD_CONTROL: u32 = 0x0002;
pub const MOD_SHIFT: u32 = 0x0004;
pub const MOD_WIN: u32 = 0x0008;
pub const MOD_NOREPEAT: u32 = 0x4000;

pub const VK_ESCAPE: u16 = 0x1B;
pub const VK_SHIFT: u16 = 0x10;
pub const VK_CONTROL: u16 = 0x11;
pub const VK_MENU: u16 = 0x12;
pub const VK_C: u16 = 0x43;
pub const VK_LWIN: u16 = 0x5B;
pub const VK_RWIN: u16 = 0x5C;
pub const VK_LSHIFT: u16 = 0xA0;
pub const VK_RSHIFT: u16 = 0xA1;
pub const VK_LCONTROL: u16 = 0xA2;
pub const VK_RCONTROL: u16 = 0xA3;
pub const VK_LMENU: u16 = 0xA4;
pub const VK_RMENU: u16 = 0xA5;
/// Unassigned key code. Sent between an Alt/Win press and its release so the
/// foreground app does not open its menu bar (Alt) or the Start menu (Win).
pub const VK_MASK: u16 = 0xE8;

pub const WH_MOUSE_LL: i32 = 14;
pub const HC_ACTION: i32 = 0;

// ---------------------------------------------------------------- clipboard / memory / misc

pub const CF_UNICODETEXT: u32 = 13;
pub const GMEM_MOVEABLE: u32 = 0x0002;
pub const ERROR_ALREADY_EXISTS: i32 = 183;
pub const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
pub const HANDLE_FLAG_INHERIT: u32 = 0x0000_0001;
pub const STARTF_USESTDHANDLES: u32 = 0x0000_0100;
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;
pub const WAIT_TIMEOUT: u32 = 258;

pub const HKEY_CURRENT_USER: HKEY = 0x8000_0001u32 as i32 as isize as HKEY;
pub const KEY_QUERY_VALUE: u32 = 0x0001;
pub const KEY_SET_VALUE: u32 = 0x0002;
pub const REG_SZ: u32 = 1;

pub const WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY: u32 = 4;
pub const WINHTTP_FLAG_SECURE: u32 = 0x0080_0000;
pub const WINHTTP_QUERY_STATUS_CODE: u32 = 19;
pub const WINHTTP_QUERY_CONTENT_LENGTH: u32 = 5;
pub const WINHTTP_QUERY_FLAG_NUMBER: u32 = 0x2000_0000;
pub const ERROR_WINHTTP_TIMEOUT: u32 = 12002;

// ---------------------------------------------------------------- structs

#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct POINT {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MSG {
    pub hwnd: HWND,
    pub message: u32,
    pub wParam: WPARAM,
    pub lParam: LPARAM,
    pub time: u32,
    pub pt: POINT,
}

#[repr(C)]
pub struct WNDCLASSEXW {
    pub cbSize: u32,
    pub style: u32,
    pub lpfnWndProc: WNDPROC,
    pub cbClsExtra: i32,
    pub cbWndExtra: i32,
    pub hInstance: HINSTANCE,
    pub hIcon: HICON,
    pub hCursor: HCURSOR,
    pub hbrBackground: HBRUSH,
    pub lpszMenuName: PCWSTR,
    pub lpszClassName: PCWSTR,
    pub hIconSm: HICON,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KEYBDINPUT {
    pub wVk: u16,
    pub wScan: u16,
    pub dwFlags: u32,
    pub time: u32,
    pub dwExtraInfo: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MOUSEINPUT {
    pub dx: i32,
    pub dy: i32,
    pub mouseData: u32,
    pub dwFlags: u32,
    pub time: u32,
    pub dwExtraInfo: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct HARDWAREINPUT {
    pub uMsg: u32,
    pub wParamL: u16,
    pub wParamH: u16,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union INPUT_0 {
    pub mi: MOUSEINPUT,
    pub ki: KEYBDINPUT,
    pub hi: HARDWAREINPUT,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct INPUT {
    pub r#type: u32,
    pub Anonymous: INPUT_0,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MSLLHOOKSTRUCT {
    pub pt: POINT,
    pub mouseData: u32,
    pub flags: u32,
    pub time: u32,
    pub dwExtraInfo: usize,
}

#[repr(C)]
pub struct CURSORINFO {
    pub cbSize: u32,
    pub flags: u32,
    pub hCursor: HCURSOR,
    pub ptScreenPos: POINT,
}

#[repr(C)]
pub struct MONITORINFO {
    pub cbSize: u32,
    pub rcMonitor: RECT,
    pub rcWork: RECT,
    pub dwFlags: u32,
}

#[repr(C)]
pub struct PAINTSTRUCT {
    pub hdc: HDC,
    pub fErase: BOOL,
    pub rcPaint: RECT,
    pub fRestore: BOOL,
    pub fIncUpdate: BOOL,
    pub rgbReserved: [u8; 32],
}

#[repr(C)]
pub struct TEXTMETRICW {
    pub tmHeight: i32,
    pub tmAscent: i32,
    pub tmDescent: i32,
    pub tmInternalLeading: i32,
    pub tmExternalLeading: i32,
    pub tmAveCharWidth: i32,
    pub tmMaxCharWidth: i32,
    pub tmWeight: i32,
    pub tmOverhang: i32,
    pub tmDigitizedAspectX: i32,
    pub tmDigitizedAspectY: i32,
    pub tmFirstChar: u16,
    pub tmLastChar: u16,
    pub tmDefaultChar: u16,
    pub tmBreakChar: u16,
    pub tmItalic: u8,
    pub tmUnderlined: u8,
    pub tmStruckOut: u8,
    pub tmPitchAndFamily: u8,
    pub tmCharSet: u8,
}

#[repr(C)]
pub struct BITMAPINFOHEADER {
    pub biSize: u32,
    pub biWidth: i32,
    pub biHeight: i32,
    pub biPlanes: u16,
    pub biBitCount: u16,
    pub biCompression: u32,
    pub biSizeImage: u32,
    pub biXPelsPerMeter: i32,
    pub biYPelsPerMeter: i32,
    pub biClrUsed: u32,
    pub biClrImportant: u32,
}

#[repr(C)]
pub struct BITMAPINFO {
    pub bmiHeader: BITMAPINFOHEADER,
    pub bmiColors: [u32; 1],
}

#[repr(C)]
pub struct ICONINFO {
    pub fIcon: BOOL,
    pub xHotspot: u32,
    pub yHotspot: u32,
    pub hbmMask: HBITMAP,
    pub hbmColor: HBITMAP,
}

#[repr(C)]
pub struct INITCOMMONCONTROLSEX {
    pub dwSize: u32,
    pub dwICC: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct GUID {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

#[repr(C)]
pub struct NOTIFYICONDATAW {
    pub cbSize: u32,
    pub hWnd: HWND,
    pub uID: u32,
    pub uFlags: u32,
    pub uCallbackMessage: u32,
    pub hIcon: HICON,
    pub szTip: [u16; 128],
    pub dwState: u32,
    pub dwStateMask: u32,
    pub szInfo: [u16; 256],
    /// Union with uTimeout.
    pub uVersion: u32,
    pub szInfoTitle: [u16; 64],
    pub dwInfoFlags: u32,
    pub guidItem: GUID,
    pub hBalloonIcon: HICON,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct SYSTEMTIME {
    pub wYear: u16,
    pub wMonth: u16,
    pub wDayOfWeek: u16,
    pub wDay: u16,
    pub wHour: u16,
    pub wMinute: u16,
    pub wSecond: u16,
    pub wMilliseconds: u16,
}

#[repr(C)]
pub struct SECURITY_ATTRIBUTES {
    pub nLength: u32,
    pub lpSecurityDescriptor: *mut c_void,
    pub bInheritHandle: BOOL,
}

#[repr(C)]
pub struct STARTUPINFOW {
    pub cb: u32,
    pub lpReserved: PWSTR,
    pub lpDesktop: PWSTR,
    pub lpTitle: PWSTR,
    pub dwX: u32,
    pub dwY: u32,
    pub dwXSize: u32,
    pub dwYSize: u32,
    pub dwXCountChars: u32,
    pub dwYCountChars: u32,
    pub dwFillAttribute: u32,
    pub dwFlags: u32,
    pub wShowWindow: u16,
    pub cbReserved2: u16,
    pub lpReserved2: *mut u8,
    pub hStdInput: HANDLE,
    pub hStdOutput: HANDLE,
    pub hStdError: HANDLE,
}

#[repr(C)]
pub struct PROCESS_INFORMATION {
    pub hProcess: HANDLE,
    pub hThread: HANDLE,
    pub dwProcessId: u32,
    pub dwThreadId: u32,
}

// Layouts must match the Windows SDK (sizes on x64).
#[cfg(target_pointer_width = "64")]
const _: () = {
    assert!(std::mem::size_of::<INPUT>() == 40);
    assert!(std::mem::size_of::<MSG>() == 48);
    assert!(std::mem::size_of::<NOTIFYICONDATAW>() == 976);
    assert!(std::mem::size_of::<MSLLHOOKSTRUCT>() == 32);
    assert!(std::mem::size_of::<TEXTMETRICW>() == 60);
    assert!(std::mem::size_of::<STARTUPINFOW>() == 104);
    assert!(std::mem::size_of::<PROCESS_INFORMATION>() == 24);
    assert!(std::mem::size_of::<SECURITY_ATTRIBUTES>() == 24);
};

/// All-zero value of a plain C struct.
pub fn zeroed<T>() -> T {
    // SAFETY: only used for repr(C) structs made of integers/pointers, for
    // which all-zero is a valid value.
    unsafe { std::mem::zeroed() }
}

// ---------------------------------------------------------------- user32

windows_targets::link!("user32.dll" "system" fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> u16);
windows_targets::link!("user32.dll" "system" fn CreateWindowExW(dwexstyle: u32, lpclassname: PCWSTR, lpwindowname: PCWSTR, dwstyle: u32, x: i32, y: i32, nwidth: i32, nheight: i32, hwndparent: HWND, hmenu: HMENU, hinstance: HINSTANCE, lpparam: *const c_void) -> HWND);
windows_targets::link!("user32.dll" "system" fn DestroyWindow(hwnd: HWND) -> BOOL);
windows_targets::link!("user32.dll" "system" fn DefWindowProcW(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT);
windows_targets::link!("user32.dll" "system" fn GetMessageW(lpmsg: *mut MSG, hwnd: HWND, wmsgfiltermin: u32, wmsgfiltermax: u32) -> BOOL);
windows_targets::link!("user32.dll" "system" fn PeekMessageW(lpmsg: *mut MSG, hwnd: HWND, wmsgfiltermin: u32, wmsgfiltermax: u32, wremovemsg: u32) -> BOOL);
windows_targets::link!("user32.dll" "system" fn TranslateMessage(lpmsg: *const MSG) -> BOOL);
windows_targets::link!("user32.dll" "system" fn DispatchMessageW(lpmsg: *const MSG) -> LRESULT);
windows_targets::link!("user32.dll" "system" fn IsDialogMessageW(hdlg: HWND, lpmsg: *mut MSG) -> BOOL);
windows_targets::link!("user32.dll" "system" fn PostMessageW(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> BOOL);
windows_targets::link!("user32.dll" "system" fn SendMessageW(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT);
windows_targets::link!("user32.dll" "system" fn SendMessageTimeoutW(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, fuflags: u32, utimeout: u32, lpdwresult: *mut usize) -> LRESULT);
windows_targets::link!("user32.dll" "system" fn PostThreadMessageW(idthread: u32, msg: u32, wparam: WPARAM, lparam: LPARAM) -> BOOL);
windows_targets::link!("user32.dll" "system" fn PostQuitMessage(nexitcode: i32));
windows_targets::link!("user32.dll" "system" fn MsgWaitForMultipleObjects(ncount: u32, phandles: *const HANDLE, fwaitall: BOOL, dwmilliseconds: u32, dwwakemask: u32) -> u32);
windows_targets::link!("user32.dll" "system" fn IsChild(hwndparent: HWND, hwnd: HWND) -> BOOL);
windows_targets::link!("user32.dll" "system" fn IsWindowVisible(hwnd: HWND) -> BOOL);
windows_targets::link!("user32.dll" "system" fn ShowWindow(hwnd: HWND, ncmdshow: i32) -> BOOL);
windows_targets::link!("user32.dll" "system" fn SetWindowPos(hwnd: HWND, hwndinsertafter: HWND, x: i32, y: i32, cx: i32, cy: i32, uflags: u32) -> BOOL);
windows_targets::link!("user32.dll" "system" fn MoveWindow(hwnd: HWND, x: i32, y: i32, nwidth: i32, nheight: i32, brepaint: BOOL) -> BOOL);
windows_targets::link!("user32.dll" "system" fn GetWindowRect(hwnd: HWND, lprect: *mut RECT) -> BOOL);
windows_targets::link!("user32.dll" "system" fn GetClientRect(hwnd: HWND, lprect: *mut RECT) -> BOOL);
windows_targets::link!("user32.dll" "system" fn AdjustWindowRectExForDpi(lprect: *mut RECT, dwstyle: u32, bmenu: BOOL, dwexstyle: u32, dpi: u32) -> BOOL);
windows_targets::link!("user32.dll" "system" fn SetWindowTextW(hwnd: HWND, lpstring: PCWSTR) -> BOOL);
windows_targets::link!("user32.dll" "system" fn GetWindowTextW(hwnd: HWND, lpstring: PWSTR, nmaxcount: i32) -> i32);
windows_targets::link!("user32.dll" "system" fn GetWindowTextLengthW(hwnd: HWND) -> i32);
windows_targets::link!("user32.dll" "system" fn GetWindowLongPtrW(hwnd: HWND, nindex: i32) -> isize);
windows_targets::link!("user32.dll" "system" fn SetWindowLongPtrW(hwnd: HWND, nindex: i32, dwnewlong: isize) -> isize);
windows_targets::link!("user32.dll" "system" fn EnableWindow(hwnd: HWND, benable: BOOL) -> BOOL);
windows_targets::link!("user32.dll" "system" fn SetFocus(hwnd: HWND) -> HWND);
windows_targets::link!("user32.dll" "system" fn SetTimer(hwnd: HWND, nidevent: usize, uelapse: u32, lptimerfunc: *const c_void) -> usize);
windows_targets::link!("user32.dll" "system" fn KillTimer(hwnd: HWND, uidevent: usize) -> BOOL);
windows_targets::link!("user32.dll" "system" fn InvalidateRect(hwnd: HWND, lprect: *const RECT, berase: BOOL) -> BOOL);
windows_targets::link!("user32.dll" "system" fn BeginPaint(hwnd: HWND, lppaint: *mut PAINTSTRUCT) -> HDC);
windows_targets::link!("user32.dll" "system" fn EndPaint(hwnd: HWND, lppaint: *const PAINTSTRUCT) -> BOOL);
windows_targets::link!("user32.dll" "system" fn FillRect(hdc: HDC, lprc: *const RECT, hbr: HBRUSH) -> i32);
windows_targets::link!("user32.dll" "system" fn FrameRect(hdc: HDC, lprc: *const RECT, hbr: HBRUSH) -> i32);
windows_targets::link!("user32.dll" "system" fn DrawTextW(hdc: HDC, lpchtext: PCWSTR, cchtext: i32, lprc: *mut RECT, format: u32) -> i32);
windows_targets::link!("user32.dll" "system" fn GetDC(hwnd: HWND) -> HDC);
windows_targets::link!("user32.dll" "system" fn ReleaseDC(hwnd: HWND, hdc: HDC) -> i32);
windows_targets::link!("user32.dll" "system" fn GetSysColorBrush(nindex: i32) -> HBRUSH);
windows_targets::link!("user32.dll" "system" fn GetSysColor(nindex: i32) -> u32);
windows_targets::link!("user32.dll" "system" fn LoadCursorW(hinstance: HINSTANCE, lpcursorname: PCWSTR) -> HCURSOR);
windows_targets::link!("user32.dll" "system" fn GetCursorPos(lppoint: *mut POINT) -> BOOL);
windows_targets::link!("user32.dll" "system" fn GetCursorInfo(pci: *mut CURSORINFO) -> BOOL);
windows_targets::link!("user32.dll" "system" fn SetCursor(hcursor: HCURSOR) -> HCURSOR);
windows_targets::link!("user32.dll" "system" fn SetCapture(hwnd: HWND) -> HWND);
windows_targets::link!("user32.dll" "system" fn ReleaseCapture() -> BOOL);
windows_targets::link!("user32.dll" "system" fn MonitorFromPoint(pt: POINT, dwflags: u32) -> HMONITOR);
windows_targets::link!("user32.dll" "system" fn MonitorFromWindow(hwnd: HWND, dwflags: u32) -> HMONITOR);
windows_targets::link!("user32.dll" "system" fn GetMonitorInfoW(hmonitor: HMONITOR, lpmi: *mut MONITORINFO) -> BOOL);
windows_targets::link!("user32.dll" "system" fn GetDpiForWindow(hwnd: HWND) -> u32);
windows_targets::link!("user32.dll" "system" fn GetDpiForSystem() -> u32);
windows_targets::link!("user32.dll" "system" fn GetSystemMetrics(nindex: i32) -> i32);
windows_targets::link!("user32.dll" "system" fn GetSystemMetricsForDpi(nindex: i32, dpi: u32) -> i32);
windows_targets::link!("user32.dll" "system" fn RegisterHotKey(hwnd: HWND, id: i32, fsmodifiers: u32, vk: u32) -> BOOL);
windows_targets::link!("user32.dll" "system" fn UnregisterHotKey(hwnd: HWND, id: i32) -> BOOL);
windows_targets::link!("user32.dll" "system" fn SendInput(cinputs: u32, pinputs: *const INPUT, cbsize: i32) -> u32);
windows_targets::link!("user32.dll" "system" fn MapVirtualKeyW(ucode: u32, umaptype: u32) -> u32);
windows_targets::link!("user32.dll" "system" fn GetAsyncKeyState(vkey: i32) -> i16);
windows_targets::link!("user32.dll" "system" fn GetClipboardSequenceNumber() -> u32);
windows_targets::link!("user32.dll" "system" fn OpenClipboard(hwndnewowner: HWND) -> BOOL);
windows_targets::link!("user32.dll" "system" fn CloseClipboard() -> BOOL);
windows_targets::link!("user32.dll" "system" fn EmptyClipboard() -> BOOL);
windows_targets::link!("user32.dll" "system" fn EnumClipboardFormats(format: u32) -> u32);
windows_targets::link!("user32.dll" "system" fn GetClipboardData(uformat: u32) -> HANDLE);
windows_targets::link!("user32.dll" "system" fn SetClipboardData(uformat: u32, hmem: HANDLE) -> HANDLE);
windows_targets::link!("user32.dll" "system" fn GetClipboardFormatNameW(format: u32, lpszformatname: PWSTR, cchmaxcount: i32) -> i32);
windows_targets::link!("user32.dll" "system" fn RegisterClipboardFormatW(lpszformat: PCWSTR) -> u32);
windows_targets::link!("user32.dll" "system" fn GetForegroundWindow() -> HWND);
windows_targets::link!("user32.dll" "system" fn SetForegroundWindow(hwnd: HWND) -> BOOL);
windows_targets::link!("user32.dll" "system" fn BringWindowToTop(hwnd: HWND) -> BOOL);
windows_targets::link!("user32.dll" "system" fn GetWindowThreadProcessId(hwnd: HWND, lpdwprocessid: *mut u32) -> u32);
windows_targets::link!("user32.dll" "system" fn AttachThreadInput(idattach: u32, idattachto: u32, fattach: BOOL) -> BOOL);
windows_targets::link!("user32.dll" "system" fn WindowFromPoint(point: POINT) -> HWND);
windows_targets::link!("user32.dll" "system" fn GetAncestor(hwnd: HWND, gaflags: u32) -> HWND);
windows_targets::link!("user32.dll" "system" fn GetClassNameW(hwnd: HWND, lpclassname: PWSTR, nmaxcount: i32) -> i32);
windows_targets::link!("user32.dll" "system" fn SetWindowsHookExW(idhook: i32, lpfn: HOOKPROC, hmod: HINSTANCE, dwthreadid: u32) -> HHOOK);
windows_targets::link!("user32.dll" "system" fn UnhookWindowsHookEx(hhk: HHOOK) -> BOOL);
windows_targets::link!("user32.dll" "system" fn CallNextHookEx(hhk: HHOOK, ncode: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT);
windows_targets::link!("user32.dll" "system" fn GetDoubleClickTime() -> u32);
windows_targets::link!("user32.dll" "system" fn CreatePopupMenu() -> HMENU);
windows_targets::link!("user32.dll" "system" fn AppendMenuW(hmenu: HMENU, uflags: u32, uidnewitem: usize, lpnewitem: PCWSTR) -> BOOL);
windows_targets::link!("user32.dll" "system" fn TrackPopupMenu(hmenu: HMENU, uflags: u32, x: i32, y: i32, nreserved: i32, hwnd: HWND, prcrect: *const RECT) -> BOOL);
windows_targets::link!("user32.dll" "system" fn DestroyMenu(hmenu: HMENU) -> BOOL);
windows_targets::link!("user32.dll" "system" fn CreateIconIndirect(piconinfo: *const ICONINFO) -> HICON);
windows_targets::link!("user32.dll" "system" fn DestroyIcon(hicon: HICON) -> BOOL);
windows_targets::link!("user32.dll" "system" fn MessageBoxW(hwnd: HWND, lptext: PCWSTR, lpcaption: PCWSTR, utype: u32) -> i32);
windows_targets::link!("user32.dll" "system" fn RegisterWindowMessageW(lpstring: PCWSTR) -> u32);
windows_targets::link!("user32.dll" "system" fn SetLayeredWindowAttributes(hwnd: HWND, crkey: COLORREF, balpha: u8, dwflags: u32) -> BOOL);
windows_targets::link!("user32.dll" "system" fn SetWindowRgn(hwnd: HWND, hrgn: HRGN, bredraw: BOOL) -> i32);

// ---------------------------------------------------------------- gdi32

windows_targets::link!("gdi32.dll" "system" fn CreateFontW(cheight: i32, cwidth: i32, cescapement: i32, corientation: i32, cweight: i32, bitalic: u32, bunderline: u32, bstrikeout: u32, icharset: u32, ioutprecision: u32, iclipprecision: u32, iquality: u32, ipitchandfamily: u32, pszfacename: PCWSTR) -> HFONT);
windows_targets::link!("gdi32.dll" "system" fn DeleteObject(ho: HGDIOBJ) -> BOOL);
windows_targets::link!("gdi32.dll" "system" fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ);
windows_targets::link!("gdi32.dll" "system" fn GetTextMetricsW(hdc: HDC, lptm: *mut TEXTMETRICW) -> BOOL);
windows_targets::link!("gdi32.dll" "system" fn SetTextColor(hdc: HDC, color: COLORREF) -> COLORREF);
windows_targets::link!("gdi32.dll" "system" fn SetBkColor(hdc: HDC, color: COLORREF) -> COLORREF);
windows_targets::link!("gdi32.dll" "system" fn SetBkMode(hdc: HDC, mode: i32) -> i32);
windows_targets::link!("gdi32.dll" "system" fn CreateSolidBrush(color: COLORREF) -> HBRUSH);
windows_targets::link!("gdi32.dll" "system" fn CreateCompatibleDC(hdc: HDC) -> HDC);
windows_targets::link!("gdi32.dll" "system" fn DeleteDC(hdc: HDC) -> BOOL);
windows_targets::link!("gdi32.dll" "system" fn CreateDIBSection(hdc: HDC, pbmi: *const BITMAPINFO, usage: u32, ppvbits: *mut *mut c_void, hsection: HANDLE, offset: u32) -> HBITMAP);
windows_targets::link!("gdi32.dll" "system" fn CreateBitmap(nwidth: i32, nheight: i32, nplanes: u32, nbitcount: u32, lpbits: *const c_void) -> HBITMAP);
windows_targets::link!("gdi32.dll" "system" fn CreateRoundRectRgn(x1: i32, y1: i32, x2: i32, y2: i32, w: i32, h: i32) -> HRGN);
windows_targets::link!("gdi32.dll" "system" fn GdiFlush() -> BOOL);
windows_targets::link!("gdi32.dll" "system" fn BitBlt(hdc: HDC, x: i32, y: i32, cx: i32, cy: i32, hdcsrc: HDC, x1: i32, y1: i32, rop: u32) -> BOOL);
windows_targets::link!("gdi32.dll" "system" fn CreateCompatibleBitmap(hdc: HDC, cx: i32, cy: i32) -> HBITMAP);

// ---------------------------------------------------------------- kernel32

windows_targets::link!("kernel32.dll" "system" fn GetModuleHandleW(lpmodulename: PCWSTR) -> HMODULE);
windows_targets::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
windows_targets::link!("kernel32.dll" "system" fn GetCurrentProcessId() -> u32);
windows_targets::link!("kernel32.dll" "system" fn GlobalAlloc(uflags: u32, dwbytes: usize) -> HGLOBAL);
windows_targets::link!("kernel32.dll" "system" fn GlobalLock(hmem: HGLOBAL) -> *mut c_void);
windows_targets::link!("kernel32.dll" "system" fn GlobalUnlock(hmem: HGLOBAL) -> BOOL);
windows_targets::link!("kernel32.dll" "system" fn GlobalSize(hmem: HGLOBAL) -> usize);
windows_targets::link!("kernel32.dll" "system" fn GlobalFree(hmem: HGLOBAL) -> HGLOBAL);
windows_targets::link!("kernel32.dll" "system" fn CreateMutexW(lpmutexattributes: *const c_void, binitialowner: BOOL, lpname: PCWSTR) -> HANDLE);
windows_targets::link!("kernel32.dll" "system" fn OpenProcess(dwdesiredaccess: u32, binherithandle: BOOL, dwprocessid: u32) -> HANDLE);
windows_targets::link!("kernel32.dll" "system" fn QueryFullProcessImageNameW(hprocess: HANDLE, dwflags: u32, lpexename: PWSTR, lpdwsize: *mut u32) -> BOOL);
windows_targets::link!("kernel32.dll" "system" fn CloseHandle(hobject: HANDLE) -> BOOL);
windows_targets::link!("kernel32.dll" "system" fn GetLocalTime(lpsystemtime: *mut SYSTEMTIME));
windows_targets::link!("kernel32.dll" "system" fn MulDiv(nnumber: i32, nnumerator: i32, ndenominator: i32) -> i32);
windows_targets::link!("kernel32.dll" "system" fn CreatePipe(hreadpipe: *mut HANDLE, hwritepipe: *mut HANDLE, lppipeattributes: *const SECURITY_ATTRIBUTES, nsize: u32) -> BOOL);
windows_targets::link!("kernel32.dll" "system" fn SetHandleInformation(hobject: HANDLE, dwmask: u32, dwflags: u32) -> BOOL);
windows_targets::link!("kernel32.dll" "system" fn CreateProcessW(lpapplicationname: PCWSTR, lpcommandline: PWSTR, lpprocessattributes: *const SECURITY_ATTRIBUTES, lpthreadattributes: *const SECURITY_ATTRIBUTES, binherithandles: BOOL, dwcreationflags: u32, lpenvironment: *const c_void, lpcurrentdirectory: PCWSTR, lpstartupinfo: *const STARTUPINFOW, lpprocessinformation: *mut PROCESS_INFORMATION) -> BOOL);
windows_targets::link!("kernel32.dll" "system" fn ReadFile(hfile: HANDLE, lpbuffer: *mut c_void, nnumberofbytestoread: u32, lpnumberofbytesread: *mut u32, lpoverlapped: *mut c_void) -> BOOL);
windows_targets::link!("kernel32.dll" "system" fn PeekNamedPipe(hnamedpipe: HANDLE, lpbuffer: *mut c_void, nbuffersize: u32, lpbytesread: *mut u32, lptotalbytesavail: *mut u32, lpbytesleftthismessage: *mut u32) -> BOOL);
windows_targets::link!("kernel32.dll" "system" fn WaitForSingleObject(hhandle: HANDLE, dwmilliseconds: u32) -> u32);
windows_targets::link!("kernel32.dll" "system" fn GetExitCodeProcess(hprocess: HANDLE, lpexitcode: *mut u32) -> BOOL);
windows_targets::link!("kernel32.dll" "system" fn TerminateProcess(hprocess: HANDLE, uexitcode: u32) -> BOOL);

// ---------------------------------------------------------------- shell32, comctl32, dwmapi, shcore, advapi32

windows_targets::link!("shell32.dll" "system" fn Shell_NotifyIconW(dwmessage: u32, lpdata: *const NOTIFYICONDATAW) -> BOOL);
windows_targets::link!("shell32.dll" "system" fn ShellExecuteW(hwnd: HWND, lpoperation: PCWSTR, lpfile: PCWSTR, lpparameters: PCWSTR, lpdirectory: PCWSTR, nshowcmd: i32) -> HINSTANCE);
windows_targets::link!("comctl32.dll" "system" fn InitCommonControlsEx(picce: *const INITCOMMONCONTROLSEX) -> BOOL);
windows_targets::link!("dwmapi.dll" "system" fn DwmSetWindowAttribute(hwnd: HWND, dwattribute: u32, pvattribute: *const c_void, cbattribute: u32) -> HRESULT);
windows_targets::link!("dwmapi.dll" "system" fn DwmFlush() -> HRESULT);
windows_targets::link!("api-ms-win-shcore-scaling-l1-1-1.dll" "system" fn GetDpiForMonitor(hmonitor: HMONITOR, dpitype: i32, dpix: *mut u32, dpiy: *mut u32) -> HRESULT);
windows_targets::link!("advapi32.dll" "system" fn RegOpenKeyExW(hkey: HKEY, lpsubkey: PCWSTR, uloptions: u32, samdesired: u32, phkresult: *mut HKEY) -> i32);
windows_targets::link!("advapi32.dll" "system" fn RegQueryValueExW(hkey: HKEY, lpvaluename: PCWSTR, lpreserved: *const u32, lptype: *mut u32, lpdata: *mut u8, lpcbdata: *mut u32) -> i32);
windows_targets::link!("advapi32.dll" "system" fn RegSetValueExW(hkey: HKEY, lpvaluename: PCWSTR, reserved: u32, dwtype: u32, lpdata: *const u8, cbdata: u32) -> i32);
windows_targets::link!("advapi32.dll" "system" fn RegDeleteValueW(hkey: HKEY, lpvaluename: PCWSTR) -> i32);
windows_targets::link!("advapi32.dll" "system" fn RegCloseKey(hkey: HKEY) -> i32);

// ---------------------------------------------------------------- winhttp

windows_targets::link!("winhttp.dll" "system" fn WinHttpOpen(pszagentw: PCWSTR, dwaccesstype: u32, pszproxyw: PCWSTR, pszproxybypassw: PCWSTR, dwflags: u32) -> HINTERNET);
windows_targets::link!("winhttp.dll" "system" fn WinHttpSetTimeouts(hinternet: HINTERNET, nresolvetimeout: i32, nconnecttimeout: i32, nsendtimeout: i32, nreceivetimeout: i32) -> BOOL);
windows_targets::link!("winhttp.dll" "system" fn WinHttpConnect(hsession: HINTERNET, pswzservername: PCWSTR, nserverport: u16, dwreserved: u32) -> HINTERNET);
windows_targets::link!("winhttp.dll" "system" fn WinHttpOpenRequest(hconnect: HINTERNET, pwszverb: PCWSTR, pwszobjectname: PCWSTR, pwszversion: PCWSTR, pwszreferrer: PCWSTR, ppwszaccepttypes: *const PCWSTR, dwflags: u32) -> HINTERNET);
windows_targets::link!("winhttp.dll" "system" fn WinHttpSendRequest(hrequest: HINTERNET, lpszheaders: PCWSTR, dwheaderslength: u32, lpoptional: *const c_void, dwoptionallength: u32, dwtotallength: u32, dwcontext: usize) -> BOOL);
windows_targets::link!("winhttp.dll" "system" fn WinHttpReceiveResponse(hrequest: HINTERNET, lpreserved: *mut c_void) -> BOOL);
windows_targets::link!("winhttp.dll" "system" fn WinHttpQueryHeaders(hrequest: HINTERNET, dwinfolevel: u32, pwszname: PCWSTR, lpbuffer: *mut c_void, lpdwbufferlength: *mut u32, lpdwindex: *mut u32) -> BOOL);
windows_targets::link!("winhttp.dll" "system" fn WinHttpReadData(hrequest: HINTERNET, lpbuffer: *mut c_void, dwnumberofbytestoread: u32, lpdwnumberofbytesread: *mut u32) -> BOOL);
windows_targets::link!("winhttp.dll" "system" fn WinHttpCloseHandle(hinternet: HINTERNET) -> BOOL);

// ---------------------------------------------------------------- helpers

/// Null-terminated UTF-16 copy of `s`.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// String from a (possibly null-terminated) UTF-16 buffer.
pub fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// Copies `s` into a fixed-size UTF-16 array, truncated and null-terminated.
pub fn fill_wide(dst: &mut [u16], s: &str) {
    let max = dst.len().saturating_sub(1);
    let mut n = 0;
    for unit in s.encode_utf16().take(max) {
        dst[n] = unit;
        n += 1;
    }
    if n < dst.len() {
        dst[n] = 0;
    }
}

pub const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    r as u32 | (g as u32) << 8 | (b as u32) << 16
}

pub fn loword(v: usize) -> u16 {
    (v & 0xFFFF) as u16
}

pub fn hiword(v: usize) -> u16 {
    ((v >> 16) & 0xFFFF) as u16
}

pub fn hinstance() -> HINSTANCE {
    unsafe { GetModuleHandleW(null()) }
}

pub fn window_text(hwnd: HWND) -> String {
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; len as usize + 1];
        let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }
}

pub fn set_window_text(hwnd: HWND, text: &str) {
    let w = wide(text);
    unsafe {
        SetWindowTextW(hwnd, w.as_ptr());
    }
}

pub fn is_visible(hwnd: HWND) -> bool {
    unsafe { IsWindowVisible(hwnd) != 0 }
}

pub fn key_input(vk: u16, up: bool) -> INPUT {
    let mut flags = if up { KEYEVENTF_KEYUP } else { 0 };
    if matches!(vk, VK_RCONTROL | VK_RMENU | VK_LWIN | VK_RWIN) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    let scan = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) } as u16;
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
    }
}

pub fn send_inputs(inputs: &[INPUT]) -> u32 {
    if inputs.is_empty() {
        return 0;
    }
    unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32) }
}

pub fn is_key_down(vk: u16) -> bool {
    unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

/// Invisible message-only window, used as clipboard owner by worker threads.
pub fn create_message_window() -> HWND {
    let class = wide("STATIC");
    unsafe {
        CreateWindowExW(0, class.as_ptr(), null(), 0, 0, 0, 0, 0, HWND_MESSAGE, null_mut(), null_mut(), null())
    }
}

/// Brings our window to the foreground even when another app has focus:
/// attaching to the foreground thread's input lifts Windows' foreground lock.
pub fn force_foreground(hwnd: HWND) -> bool {
    unsafe {
        let foreground = GetForegroundWindow();
        if foreground == hwnd {
            return true;
        }
        let current = GetCurrentThreadId();
        let other = if foreground.is_null() { 0 } else { GetWindowThreadProcessId(foreground, null_mut()) };
        let attached = other != 0 && other != current && AttachThreadInput(other, current, 1) != 0;
        BringWindowToTop(hwnd);
        let ok = SetForegroundWindow(hwnd) != 0;
        if attached {
            AttachThreadInput(other, current, 0);
        }
        ok
    }
}

/// "process.exe/WindowClass" for logs (never the title: it may hold user data).
pub fn describe_window(hwnd: HWND) -> String {
    if hwnd.is_null() {
        return "none".into();
    }
    unsafe {
        let mut class = [0u16; 256];
        GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        let mut name = String::from("?");
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if !process.is_null() {
            let mut buf = [0u16; 1024];
            let mut size = buf.len() as u32;
            if QueryFullProcessImageNameW(process, 0, buf.as_mut_ptr(), &mut size) != 0 {
                let path = String::from_utf16_lossy(&buf[..size as usize]);
                name = path.rsplit('\\').next().unwrap_or(&path).to_string();
            }
            CloseHandle(process);
        }
        let own = if pid == GetCurrentProcessId() { " [this app]" } else { "" };
        format!("{name}/{}{own}", from_wide(&class))
    }
}

/// Sleeps, but keeps answering messages other threads *send* to this thread.
///
/// After restoring the clipboard, our hidden window owns it. When another app
/// copies, Windows sends that window WM_DESTROYCLIPBOARD and makes the copying
/// app wait for the answer: a plain sleep would stall that app's Ctrl+C until
/// we stop waiting. Posted messages (hotkeys...) stay queued.
pub fn wait_pumping_sent(duration: Duration) {
    let deadline = Instant::now() + duration;
    let mut msg: MSG = zeroed();
    loop {
        unsafe {
            PeekMessageW(&mut msg, null_mut(), 0, 0, PM_NOREMOVE | PM_QS_SENDMESSAGE);
        }
        let now = Instant::now();
        if now >= deadline {
            return;
        }
        let ms = (deadline - now).as_millis().clamp(1, u32::MAX as u128) as u32;
        unsafe {
            MsgWaitForMultipleObjects(0, null(), 0, ms, QS_SENDMESSAGE);
        }
    }
}

/// False if another instance already holds the named mutex.
pub fn acquire_single_instance(name: &str) -> bool {
    let w = wide(name);
    unsafe {
        let handle = CreateMutexW(null(), 0, w.as_ptr());
        let already = std::io::Error::last_os_error().raw_os_error() == Some(ERROR_ALREADY_EXISTS);
        // The handle is intentionally kept open for the life of the process.
        !handle.is_null() && !already
    }
}

/// Returns the button pressed (IDYES...).
pub fn message_box(owner: HWND, text: &str, title: &str, flags: u32) -> i32 {
    let (t, c) = (wide(text), wide(title));
    unsafe { MessageBoxW(owner, t.as_ptr(), c.as_ptr(), flags | MB_SETFOREGROUND) }
}

/// Output of a program run by [`run_hidden`].
pub struct ProcessOutput {
    pub exit_code: u32,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// Runs `command_line` (program and arguments, quoted as on a command line)
/// without a console window and collects what it prints. Killed after
/// `timeout`. Errors are user-facing (Vietnamese).
///
/// Smaller than std::process::Command, which adds ~80 KB to the exe.
pub fn run_hidden(command_line: &str, timeout: Duration) -> Result<ProcessOutput, String> {
    /// A pipe whose write end the child inherits.
    fn pipe() -> Option<(HANDLE, HANDLE)> {
        let sa = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: null_mut(),
            bInheritHandle: 1,
        };
        let (mut read, mut write) = (null_mut(), null_mut());
        unsafe {
            if CreatePipe(&mut read, &mut write, &sa, 0) == 0 {
                return None;
            }
            SetHandleInformation(read, HANDLE_FLAG_INHERIT, 0);
        }
        Some((read, write))
    }

    /// Reads what is available now; false once the pipe is closed and empty.
    fn drain(pipe: HANDLE, into: &mut Vec<u8>) -> bool {
        let mut buf = [0u8; 4096];
        loop {
            let mut available = 0u32;
            unsafe {
                if PeekNamedPipe(pipe, null_mut(), 0, null_mut(), &mut available, null_mut()) == 0 {
                    return false; // broken pipe: the child exited and everything was read
                }
                if available == 0 {
                    return true;
                }
                let mut read = 0u32;
                if ReadFile(pipe, buf.as_mut_ptr().cast(), buf.len() as u32, &mut read, null_mut()) == 0 || read == 0 {
                    return false;
                }
                into.extend_from_slice(&buf[..read as usize]);
            }
        }
    }

    let error = |what: &str| format!("{what}: {}", std::io::Error::last_os_error());
    let (out_read, out_write) = pipe().ok_or_else(|| error("Không tạo được pipe"))?;
    let Some((err_read, err_write)) = pipe() else {
        unsafe {
            CloseHandle(out_read);
            CloseHandle(out_write);
        }
        return Err(error("Không tạo được pipe"));
    };
    let mut startup: STARTUPINFOW = zeroed();
    startup.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
    startup.dwFlags = STARTF_USESTDHANDLES;
    startup.hStdOutput = out_write;
    startup.hStdError = err_write;
    let mut info: PROCESS_INFORMATION = zeroed();
    let mut command = wide(command_line);
    let started = unsafe {
        CreateProcessW(null(), command.as_mut_ptr(), null(), null(), 1, CREATE_NO_WINDOW, null(), null(), &startup, &mut info)
    };
    let start_error = error("Không chạy được chương trình");
    unsafe {
        // The child has its own copies; ours must go so the pipes close when it exits.
        CloseHandle(out_write);
        CloseHandle(err_write);
    }
    if started == 0 {
        unsafe {
            CloseHandle(out_read);
            CloseHandle(err_read);
        }
        return Err(start_error);
    }
    unsafe {
        CloseHandle(info.hThread);
    }

    let deadline = Instant::now() + timeout;
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let (mut out_open, mut err_open) = (true, true);
    let mut timed_out = false;
    while out_open || err_open {
        out_open = out_open && drain(out_read, &mut stdout);
        err_open = err_open && drain(err_read, &mut stderr);
        if Instant::now() > deadline {
            timed_out = true;
            break;
        }
        if out_open || err_open {
            unsafe {
                WaitForSingleObject(info.hProcess, 15); // returns early when the child exits
            }
        }
    }
    let mut exit_code = 1u32;
    unsafe {
        if timed_out || WaitForSingleObject(info.hProcess, 5000) == WAIT_TIMEOUT {
            timed_out = true;
            TerminateProcess(info.hProcess, 1);
            WaitForSingleObject(info.hProcess, 2000);
        } else {
            GetExitCodeProcess(info.hProcess, &mut exit_code);
        }
        CloseHandle(info.hProcess);
        CloseHandle(out_read);
        CloseHandle(err_read);
    }
    if timed_out {
        return Err("Chương trình chạy quá lâu, đã dừng.".into());
    }
    Ok(ProcessOutput { exit_code, stdout, stderr })
}

/// An HWND that may be moved to another thread (only used for PostMessage).
#[derive(Clone, Copy)]
pub struct SendHwnd(pub HWND);
unsafe impl Send for SendHwnd {}
unsafe impl Sync for SendHwnd {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    /// Thread A owns a window and calls `wait`; we SendMessage to that window.
    fn send_while_owner_waits(wait: fn(Duration)) -> (bool, Duration) {
        let (tx, rx) = mpsc::channel();
        let owner = std::thread::spawn(move || {
            let hwnd = create_message_window();
            tx.send(SendHwnd(hwnd)).unwrap();
            wait(Duration::from_secs(1));
            unsafe {
                DestroyWindow(hwnd);
            }
        });
        let hwnd = rx.recv().unwrap().0;
        std::thread::sleep(Duration::from_millis(50)); // owner is now waiting
        let mut result = 0usize;
        let started = Instant::now();
        let ok = unsafe { SendMessageTimeoutW(hwnd, WM_NULL, 0, 0, 0x0002, 500, &mut result) } != 0;
        let elapsed = started.elapsed();
        owner.join().unwrap();
        (ok, elapsed)
    }

    // Regression: the capture thread must answer messages sent to its window
    // (WM_DESTROYCLIPBOARD from a copying app) while it waits.
    #[test]
    fn wait_pumping_sent_answers_sent_messages() {
        let (ok, elapsed) = send_while_owner_waits(wait_pumping_sent);
        assert!(ok && elapsed < Duration::from_millis(200), "{ok} {elapsed:?}");
    }

    #[test]
    fn plain_sleep_would_block_the_sender() {
        let (ok, elapsed) = send_while_owner_waits(std::thread::sleep);
        assert!(!ok || elapsed >= Duration::from_millis(400), "{ok} {elapsed:?}");
    }

    #[test]
    fn run_hidden_collects_output_and_exit_code() {
        let out = run_hidden(r#"cmd.exe /d /c "echo hello& echo oops 1>&2& exit /b 3""#, Duration::from_secs(10)).unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "hello");
        assert_eq!(String::from_utf8_lossy(&out.stderr).trim(), "oops");
        assert_eq!(out.exit_code, 3);

        // More output than a pipe buffer holds: must not deadlock.
        let big = run_hidden(r#"cmd.exe /d /c "for /l %i in (1,1,3000) do @echo line %i""#, Duration::from_secs(20)).unwrap();
        assert_eq!(String::from_utf8_lossy(&big.stdout).lines().count(), 3000);
        assert_eq!(big.exit_code, 0);
    }

    #[test]
    fn run_hidden_kills_on_timeout_and_reports_missing_program() {
        let started = Instant::now();
        let slow = run_hidden("ping.exe -n 30 127.0.0.1", Duration::from_millis(500));
        assert!(slow.is_err() && started.elapsed() < Duration::from_secs(5));
        assert!(run_hidden(r#""Z:\no\such\program.exe""#, Duration::from_secs(5)).is_err());
    }

    #[test]
    fn wide_strings() {
        assert_eq!(from_wide(&wide("Tiếng Việt")), "Tiếng Việt");
        let mut buf = [0u16; 4];
        fill_wide(&mut buf, "abcdef");
        assert_eq!(from_wide(&buf), "abc");
    }
}
