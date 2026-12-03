//! Start with Windows via HKCU\...\Run (per user, no admin rights needed).

use std::ptr::{null, null_mut};

use crate::win32::*;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "TusTran";

fn launch_command() -> String {
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
    format!("\"{exe}\" --autostart")
}

struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            RegCloseKey(self.0);
        }
    }
}

fn open(access: u32) -> Option<Key> {
    let path = wide(RUN_KEY);
    let mut key: HKEY = null_mut();
    let status = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, access, &mut key) };
    (status == 0).then_some(Key(key))
}

pub fn is_enabled() -> bool {
    let Some(key) = open(KEY_QUERY_VALUE) else {
        return false;
    };
    let name = wide(VALUE_NAME);
    let mut size = 0u32;
    let status = unsafe { RegQueryValueExW(key.0, name.as_ptr(), null(), null_mut(), null_mut(), &mut size) };
    status == 0 && size > 2
}

pub fn set_enabled(enabled: bool) -> Result<(), String> {
    let key = open(KEY_SET_VALUE | KEY_QUERY_VALUE).ok_or("không mở được khóa Run trong registry")?;
    let name = wide(VALUE_NAME);
    let status = unsafe {
        if enabled {
            let value = wide(&launch_command());
            RegSetValueExW(key.0, name.as_ptr(), 0, REG_SZ, value.as_ptr() as *const u8, (value.len() * 2) as u32)
        } else {
            match RegDeleteValueW(key.0, name.as_ptr()) {
                2 => 0, // ERROR_FILE_NOT_FOUND: already absent
                other => other,
            }
        }
    };
    if status == 0 {
        Ok(())
    } else {
        Err(format!("lỗi registry {status}"))
    }
}
