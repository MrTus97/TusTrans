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
    let mut response = Vec::new();
    let status = request("POST", host, path_and_query, headers, body, timeout_ms, &mut |chunk, _| {
        response.extend_from_slice(chunk);
        true
    })?;
    Ok((status, response))
}

/// GET https://{host}{path_and_query}, following redirects, and hand the
/// body to `sink` in chunks along with the total size (0 if the server did
/// not say). `sink` returns false to stop. `timeout_ms` applies to each
/// network operation, not to the whole download. Returns the final status;
/// the body of an error status is passed to `sink` too.
pub fn get(
    host: &str,
    path_and_query: &str,
    timeout_ms: u32,
    sink: &mut dyn FnMut(&[u8], u64) -> bool,
) -> Result<u32, HttpError> {
    request("GET", host, path_and_query, "", &[], timeout_ms, sink)
}

fn request(
    verb: &str,
    host: &str,
    path_and_query: &str,
    headers: &str,
    body: &[u8],
    timeout_ms: u32,
    sink: &mut dyn FnMut(&[u8], u64) -> bool,
) -> Result<u32, HttpError> {
    let agent = wide(USER_AGENT);
    let host_w = wide(host);
    let verb = wide(verb);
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
        let number = |query: u32| {
            let mut value: u32 = 0;
            let mut size = std::mem::size_of::<u32>() as u32;
            let ok = WinHttpQueryHeaders(
                request.0,
                query | WINHTTP_QUERY_FLAG_NUMBER,
                null(),
                &mut value as *mut u32 as *mut c_void,
                &mut size,
                null_mut(),
            );
            if ok != 0 { value } else { 0 }
        };
        let status = number(WINHTTP_QUERY_STATUS_CODE);
        let total = number(WINHTTP_QUERY_CONTENT_LENGTH) as u64;
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let mut read = 0u32;
            if WinHttpReadData(request.0, buf.as_mut_ptr() as *mut c_void, buf.len() as u32, &mut read) == 0 {
                return Err(HttpError::last());
            }
            if read == 0 || !sink(&buf[..read as usize], total) {
                break;
            }
        }
        Ok(status)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "downloads from GitHub"]
    fn live_download_follows_redirects() {
        // A release asset: github.com redirects to a CDN host.
        let (mut size, mut total) = (0u64, 0u64);
        let status = get("github.com", "/MrTus97/TusTrans/releases/latest/download/TusTran-portable.zip", 15_000, &mut |chunk, t| {
            size += chunk.len() as u64;
            total = t;
            true
        })
        .expect("download failed");
        assert_eq!(status, 200);
        assert!(size > 100_000 && size == total, "{size} of {total}");
    }
}
