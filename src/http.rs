//! HTTPS through WinHTTP: built into Windows, follows the system proxy
//! settings (including PAC) and trusts the Windows certificate store, like a
//! browser does. No TLS library to ship.
//!
//! A new session per request is fine: on Windows 11, WinHTTP reuses its open
//! connection to the server even across sessions (measured: about 2 ms slower
//! than sharing one session, against roughly 1 s that Google takes to
//! translate a new sentence).

use std::ffi::c_void;
use std::ptr::{null, null_mut};

use crate::win32::*;

const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64)";

#[derive(Debug)]
pub struct HttpError {
    /// Win32 / WinHTTP error code (12002 = timeout, 12007 = name not resolved...).
    pub code: u32,
}

impl HttpError {
    pub fn is_timeout(&self) -> bool {
        self.code == ERROR_WINHTTP_TIMEOUT
    }

    fn last() -> HttpError {
        HttpError { code: std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32 }
    }
}

struct Handle(HINTERNET);

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                WinHttpCloseHandle(self.0);
            }
        }
    }
}

fn check(handle: HINTERNET) -> Result<Handle, HttpError> {
    if handle.is_null() {
        Err(HttpError::last())
    } else {
        Ok(Handle(handle))
    }
}

/// POST `body` to https://{host}{path_and_query}. `headers` holds extra
/// request headers, each ending in "\r\n". Returns (status code, body).
pub fn post(
    host: &str,
    path_and_query: &str,
    headers: &str,
    body: &[u8],
    timeout_ms: u32,
) -> Result<(u32, Vec<u8>), HttpError> {
    let agent = wide(USER_AGENT);
    let host_w = wide(host);
    let verb = wide("POST");
    let object = wide(path_and_query);
    let headers_w = wide(&format!("Accept: application/json,*/*\r\n{headers}"));
    // Bodies here are at most a few dozen KB.
    let body_len = body.len() as u32;
    let body_ptr = if body.is_empty() { null() } else { body.as_ptr() as *const c_void };
    unsafe {
        let session = check(WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0))?;
        let t = timeout_ms.min(i32::MAX as u32) as i32;
        WinHttpSetTimeouts(session.0, t, t, t, t);
        let connect = check(WinHttpConnect(session.0, host_w.as_ptr(), 443, 0))?;
        let request = check(WinHttpOpenRequest(
            connect.0,
            verb.as_ptr(),
            object.as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        if WinHttpSendRequest(request.0, headers_w.as_ptr(), u32::MAX, body_ptr, body_len, body_len, 0) == 0 {
            return Err(HttpError::last());
        }
        if WinHttpReceiveResponse(request.0, null_mut()) == 0 {
            return Err(HttpError::last());
        }
        let mut status: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            &mut status as *mut u32 as *mut c_void,
            &mut size,
            null_mut(),
        );
        let mut response = Vec::new();
        let mut buf = vec![0u8; 16 * 1024];
        loop {
            let mut read = 0u32;
            if WinHttpReadData(request.0, buf.as_mut_ptr() as *mut c_void, buf.len() as u32, &mut read) == 0 {
                return Err(HttpError::last());
            }
            if read == 0 {
                break;
            }
            response.extend_from_slice(&buf[..read as usize]);
        }
        Ok((status, response))
    }
}
