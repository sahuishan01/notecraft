use crate::core::models::DesktopError;
use crate::core::sync::{ApiTransport, HttpResponse};
use crate::win::utf16;
use sha2::{Digest, Sha256};
use std::ffi::c_void;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;
use windows_sys::Win32::Networking::WinHttp::{
    WinHttpAddRequestHeaders, WinHttpCloseHandle, WinHttpConnect, WinHttpCrackUrl,
    WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable, WinHttpQueryHeaders,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, URL_COMPONENTS,
    WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_ADDREQ_FLAG_ADD, WINHTTP_ADDREQ_FLAG_REPLACE,
    WINHTTP_FLAG_SECURE, WINHTTP_INTERNET_SCHEME_HTTPS,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};

struct WinHttpHandle(*mut c_void);

impl Drop for WinHttpHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                WinHttpCloseHandle(self.0);
            }
        }
    }
}

struct ParsedUrl {
    host: String,
    port: u16,
    path_and_query: String,
    is_https: bool,
}

fn crack_url(url: &str) -> Result<ParsedUrl, DesktopError> {
    let url_w = utf16(url);
    let mut host_buf = vec![0_u16; 256];
    let mut path_buf = vec![0_u16; 2048];
    let mut extra_buf = vec![0_u16; 2048];

    let mut comps = URL_COMPONENTS {
        dwStructSize: std::mem::size_of::<URL_COMPONENTS>() as u32,
        lpszScheme: std::ptr::null_mut(),
        dwSchemeLength: 0,
        nScheme: 0,
        lpszHostName: host_buf.as_mut_ptr(),
        dwHostNameLength: host_buf.len() as u32,
        nPort: 0,
        lpszUserName: std::ptr::null_mut(),
        dwUserNameLength: 0,
        lpszPassword: std::ptr::null_mut(),
        dwPasswordLength: 0,
        lpszUrlPath: path_buf.as_mut_ptr(),
        dwUrlPathLength: path_buf.len() as u32,
        lpszExtraInfo: extra_buf.as_mut_ptr(),
        dwExtraInfoLength: extra_buf.len() as u32,
    };

    let ok = unsafe {
        WinHttpCrackUrl(
            url_w.as_ptr(),
            (url_w.len().saturating_sub(1)) as u32,
            0,
            &mut comps,
        )
    };
    if ok == 0 {
        return Err(DesktopError::InvalidConfig(format!("Invalid URL: {url}")));
    }

    let host = String::from_utf16_lossy(&host_buf[..comps.dwHostNameLength as usize]);
    let path = String::from_utf16_lossy(&path_buf[..comps.dwUrlPathLength as usize]);
    let extra = String::from_utf16_lossy(&extra_buf[..comps.dwExtraInfoLength as usize]);
    let combined_path = if path.is_empty() {
        format!("/{extra}")
    } else {
        format!("{path}{extra}")
    };
    let is_https = comps.nScheme == WINHTTP_INTERNET_SCHEME_HTTPS;
    let port = if comps.nPort == 0 {
        if is_https { 443 } else { 80 }
    } else {
        comps.nPort
    };

    Ok(ParsedUrl {
        host,
        port,
        path_and_query: combined_path,
        is_https,
    })
}

pub struct WinHttpTransport;

impl WinHttpTransport {
    fn open_and_send(
        &self,
        method: &str,
        url: &str,
        body: Option<&[u8]>,
        headers: &[(&str, &str)],
    ) -> Result<(WinHttpHandle, WinHttpHandle, WinHttpHandle, u16), DesktopError> {
        let parsed = crack_url(url)?;
        let ua_w = utf16("NoteCraft-Desktop/0.1");
        let session = unsafe {
            WinHttpOpen(
                ua_w.as_ptr(),
                WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                std::ptr::null(),
                std::ptr::null(),
                0,
            )
        };
        if session.is_null() {
            return Err(DesktopError::Network("WinHttpOpen failed".into()));
        }
        let session_h = WinHttpHandle(session);

        let host_w = utf16(&parsed.host);
        let connect = unsafe { WinHttpConnect(session_h.0, host_w.as_ptr(), parsed.port, 0) };
        if connect.is_null() {
            return Err(DesktopError::Network(format!(
                "WinHttpConnect failed for {}",
                parsed.host
            )));
        }
        let connect_h = WinHttpHandle(connect);

        let method_w = utf16(method);
        let path_w = utf16(&parsed.path_and_query);
        let flags = if parsed.is_https { WINHTTP_FLAG_SECURE } else { 0 };
        let req = unsafe {
            WinHttpOpenRequest(
                connect_h.0,
                method_w.as_ptr(),
                path_w.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                flags,
            )
        };
        if req.is_null() {
            return Err(DesktopError::Network("WinHttpOpenRequest failed".into()));
        }
        let req_h = WinHttpHandle(req);

        for (k, v) in headers {
            let line = utf16(&format!("{k}: {v}\r\n"));
            unsafe {
                WinHttpAddRequestHeaders(
                    req_h.0,
                    line.as_ptr(),
                    u32::MAX,
                    WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE,
                );
            }
        }

        let (ptr, len) = match body {
            Some(b) => (b.as_ptr() as *const c_void, b.len() as u32),
            None => (std::ptr::null(), 0),
        };
        let sent = unsafe {
            WinHttpSendRequest(req_h.0, std::ptr::null(), 0, ptr, len, len, 0)
        };
        if sent == 0 {
            return Err(DesktopError::Network(format!(
                "Request send failed ({url})"
            )));
        }

        let recv = unsafe { WinHttpReceiveResponse(req_h.0, std::ptr::null_mut()) };
        if recv == 0 {
            return Err(DesktopError::Network(format!(
                "Response receive failed ({url})"
            )));
        }

        let mut status_code: u32 = 0;
        let mut status_size: u32 = std::mem::size_of::<u32>() as u32;
        let status_ok = unsafe {
            WinHttpQueryHeaders(
                req_h.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                std::ptr::null(),
                &mut status_code as *mut u32 as *mut c_void,
                &mut status_size,
                std::ptr::null_mut(),
            )
        };
        if status_ok == 0 {
            return Err(DesktopError::Network("Failed to query HTTP status".into()));
        }

        Ok((session_h, connect_h, req_h, status_code as u16))
    }
}

impl ApiTransport for WinHttpTransport {
    fn request(
        &self,
        method: &str,
        url: &str,
        body: Option<&[u8]>,
        headers: &[(&str, &str)],
    ) -> Result<HttpResponse, DesktopError> {
        let (_sess, _conn, req_h, status) = self.open_and_send(method, url, body, headers)?;
        let mut out = Vec::new();
        loop {
            let mut avail: u32 = 0;
            let ok = unsafe { WinHttpQueryDataAvailable(req_h.0, &mut avail) };
            if ok == 0 {
                return Err(DesktopError::Network("WinHttpQueryDataAvailable failed".into()));
            }
            if avail == 0 {
                break;
            }
            let chunk_size = (avail as usize).min(65_536);
            let mut buf = vec![0_u8; chunk_size];
            let mut read: u32 = 0;
            let read_ok = unsafe {
                WinHttpReadData(req_h.0, buf.as_mut_ptr() as *mut c_void, chunk_size as u32, &mut read)
            };
            if read_ok == 0 {
                return Err(DesktopError::Network("WinHttpReadData failed".into()));
            }
            if read == 0 {
                break;
            }
            out.extend_from_slice(&buf[..read as usize]);
        }
        Ok(HttpResponse { status, body: out })
    }
}

pub fn download_file_verified(
    url: &str,
    bearer_token: Option<&str>,
    dest: &Path,
    expected_sha256: &str,
) -> Result<(), DesktopError> {
    let transport = WinHttpTransport;
    let auth_val = bearer_token.map(|t| format!("Bearer {t}"));
    let mut headers = Vec::new();
    if let Some(ref a) = auth_val {
        headers.push(("Authorization", a.as_str()));
    }
    let (_sess, _conn, req_h, status) = transport.open_and_send("GET", url, None, &headers)?;
    if !(200..300).contains(&status) {
        return Err(DesktopError::Http {
            status,
            message: format!("Installer download returned HTTP {status}"),
        });
    }

    let file = File::create(dest)
        .map_err(|e| DesktopError::Network(format!("Cannot create {}: {e}", dest.display())))?;
    let mut writer = BufWriter::new(file);
    let mut hasher = Sha256::new();

    loop {
        let mut avail: u32 = 0;
        let ok = unsafe { WinHttpQueryDataAvailable(req_h.0, &mut avail) };
        if ok == 0 {
            return Err(DesktopError::Network("Download query failed".into()));
        }
        if avail == 0 {
            break;
        }
        let chunk_size = (avail as usize).min(16_384);
        let mut buf = vec![0_u8; chunk_size];
        let mut read: u32 = 0;
        let read_ok = unsafe {
            WinHttpReadData(req_h.0, buf.as_mut_ptr() as *mut c_void, chunk_size as u32, &mut read)
        };
        if read_ok == 0 {
            return Err(DesktopError::Network("Download read failed".into()));
        }
        if read == 0 {
            break;
        }
        let slice = &buf[..read as usize];
        hasher.update(slice);
        writer
            .write_all(slice)
            .map_err(|e| DesktopError::Network(format!("File write error: {e}")))?;
    }
    writer
        .flush()
        .map_err(|e| DesktopError::Network(format!("File flush error: {e}")))?;

    if !expected_sha256.trim().is_empty() {
        let actual: String = hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        if actual != expected_sha256.trim().to_ascii_lowercase() {
            let _ = std::fs::remove_file(dest);
            return Err(DesktopError::Http {
                status: 422,
                message: format!(
                    "SHA-256 verification failed (expected {expected_sha256}, got {actual})"
                ),
            });
        }
    }

    Ok(())
}
