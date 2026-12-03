//! Raw clipboard access: read text, snapshot and restore every format.
//! Used from the capture thread with a window it owns.

use std::ptr::copy_nonoverlapping;
use std::sync::OnceLock;
use std::time::Duration;

use crate::win32::*;

/// Formats whose handle is a GDI object, not memory we can copy. The system
/// rebuilds CF_BITMAP etc. from CF_DIB, which we do keep.
const SKIP_FORMATS: [u32; 8] = [2, 3, 9, 14, 0x80, 0x82, 0x83, 0x8E];
/// OLE bookkeeping formats pointing at the original app's live data object.
const SKIP_NAMES: [&str; 2] = ["DataObject", "Ole Private Data"];
const MAX_FORMAT_BYTES: usize = 64 * 1024 * 1024;

pub type Snapshot = Vec<(u32, Vec<u8>)>;

#[derive(Debug)]
pub struct Busy;

/// Data in this format keeps a write out of Win+V history and cloud clipboard,
/// so restoring the old content does not add a duplicate entry.
fn exclude_from_history_format() -> u32 {
    static FORMAT: OnceLock<u32> = OnceLock::new();
    *FORMAT.get_or_init(|| {
        let name = wide("ExcludeClipboardContentFromMonitorProcessing");
        unsafe { RegisterClipboardFormatW(name.as_ptr()) }
    })
}

struct Opened;

impl Drop for Opened {
    fn drop(&mut self) {
        unsafe {
            CloseClipboard();
        }
    }
}

fn open(hwnd: HWND) -> Result<Opened, Busy> {
    // Another app (often the one that just copied) may still hold it; it may
    // even be waiting for our window to answer, hence the pumping wait.
    for _ in 0..30 {
        if unsafe { OpenClipboard(hwnd) } != 0 {
            return Ok(Opened);
        }
        wait_pumping_sent(Duration::from_millis(10));
    }
    Err(Busy)
}

fn format_name(format: u32) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetClipboardFormatNameW(format, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

unsafe fn read_global(handle: HANDLE) -> Option<Vec<u8>> {
    let size = GlobalSize(handle);
    if size == 0 || size > MAX_FORMAT_BYTES {
        return None;
    }
    let ptr = GlobalLock(handle) as *const u8;
    if ptr.is_null() {
        return None;
    }
    let data = std::slice::from_raw_parts(ptr, size).to_vec();
    GlobalUnlock(handle);
    Some(data)
}

unsafe fn write_global(format: u32, data: &[u8]) -> bool {
    let handle = GlobalAlloc(GMEM_MOVEABLE, data.len().max(1));
    if handle.is_null() {
        return false;
    }
    let ptr = GlobalLock(handle) as *mut u8;
    if ptr.is_null() {
        GlobalFree(handle);
        return false;
    }
    copy_nonoverlapping(data.as_ptr(), ptr, data.len());
    GlobalUnlock(handle);
    if SetClipboardData(format, handle).is_null() {
        GlobalFree(handle); // ownership passes to the system only on success
        return false;
    }
    true
}

/// Copies every memory-based format currently on the clipboard.
pub fn snapshot(hwnd: HWND) -> Option<Snapshot> {
    let Ok(_opened) = open(hwnd) else {
        crate::log_warn!("Could not open clipboard to back it up");
        return None;
    };
    let mut items = Snapshot::new();
    let mut format = 0;
    loop {
        format = unsafe { EnumClipboardFormats(format) };
        if format == 0 {
            break;
        }
        if SKIP_FORMATS.contains(&format) {
            continue;
        }
        if format >= 0xC000 && SKIP_NAMES.contains(&format_name(format).as_str()) {
            continue;
        }
        let handle = unsafe { GetClipboardData(format) };
        if handle.is_null() {
            continue;
        }
        if let Some(data) = unsafe { read_global(handle) } {
            items.push((format, data));
        }
    }
    Some(items)
}

pub fn restore(hwnd: HWND, items: &Snapshot) -> bool {
    let Ok(_opened) = open(hwnd) else {
        crate::log_warn!("Could not open clipboard to restore it");
        return false;
    };
    unsafe {
        EmptyClipboard();
        for (format, data) in items {
            write_global(*format, data);
        }
        if !items.is_empty() {
            write_global(exclude_from_history_format(), &[0, 0, 0, 0]);
        }
    }
    true
}

pub fn read_text(hwnd: HWND) -> Result<Option<String>, Busy> {
    let _opened = open(hwnd)?;
    let handle = unsafe { GetClipboardData(CF_UNICODETEXT) };
    if handle.is_null() {
        return Ok(None);
    }
    let Some(data) = (unsafe { read_global(handle) }) else {
        return Ok(None);
    };
    let units: Vec<u16> = data.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
    Ok(Some(from_wide(&units)))
}

pub fn set_text(hwnd: HWND, text: &str, keep_out_of_history: bool) -> bool {
    let Ok(_opened) = open(hwnd) else {
        return false;
    };
    let bytes: Vec<u8> = wide(text).iter().flat_map(|u| u.to_le_bytes()).collect();
    unsafe {
        EmptyClipboard();
        let ok = write_global(CF_UNICODETEXT, &bytes);
        if keep_out_of_history {
            write_global(exclude_from_history_format(), &[0, 0, 0, 0]);
        }
        ok
    }
}
