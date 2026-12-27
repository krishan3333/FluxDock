//! Fetches small public documents over HTTPS, with Windows' own client. It uses
//! the proxy and the certificates that Windows is set up with.

use std::{
    ffi::c_void,
    time::{Duration, Instant},
};

use windows::{
    core::{w, Error as NativeError, HSTRING, PCWSTR},
    Win32::Networking::WinHttp::{
        WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders,
        WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption,
        WinHttpSetTimeouts, INTERNET_DEFAULT_HTTPS_PORT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
        WINHTTP_DISABLE_AUTHENTICATION, WINHTTP_DISABLE_COOKIES, WINHTTP_FLAG_SECURE,
        WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3,
        WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_OPTION_REDIRECT_POLICY,
        WINHTTP_OPTION_REDIRECT_POLICY_NEVER, WINHTTP_OPTION_SECURE_PROTOCOLS,
        WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
    },
};

use crate::utils::{Error, Result};

/// Says nothing about the user, the computer or this program.
const USER_AGENT: PCWSTR = w!("desktop-weather/1.0");
/// For each step: finding the server, connecting, sending and every read.
const STEP_MS: i32 = 10_000;
/// For the answer as a whole, however slowly it trickles in.
const PATIENCE: Duration = Duration::from_secs(20);
const OK: u32 = 200;

/// Closes itself. Requests must go before their connection and session, which
/// happens by itself when they are made in that order.
struct Handle(*mut c_void);

impl Handle {
    fn new(handle: *mut c_void) -> windows::core::Result<Self> {
        if handle.is_null() {
            Err(NativeError::from_thread())
        } else {
            Ok(Self(handle))
        }
    }

    fn set(&self, option: u32, value: u32) -> windows::core::Result<()> {
        unsafe { WinHttpSetOption(Some(self.0), option, Some(&value.to_ne_bytes())) }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

/// Returns the body of `https://{host}{path}`, or an error if it is longer than
/// `limit` bytes. Follows no redirects and keeps no cookies. Blocks.
pub fn get(host: &str, path: &str, limit: usize) -> Result<Vec<u8>> {
    let unreachable = |error: NativeError| {
        // The address is left out, because it says where the user is.
        log::warn!("No answer from {host}: {error}");
        Error::Unreachable
    };
    let started = Instant::now();
    unsafe {
        let session = Handle::new(WinHttpOpen(
            USER_AGENT,
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, STEP_MS, STEP_MS, STEP_MS, STEP_MS)?;
        session.set(
            WINHTTP_OPTION_SECURE_PROTOCOLS,
            WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2 | WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3,
        )?;
        let connection = Handle::new(WinHttpConnect(
            session.0,
            &HSTRING::from(host),
            INTERNET_DEFAULT_HTTPS_PORT,
            0,
        ))?;
        let request = Handle::new(WinHttpOpenRequest(
            connection.0,
            w!("GET"),
            &HSTRING::from(path),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        request.set(
            WINHTTP_OPTION_REDIRECT_POLICY,
            WINHTTP_OPTION_REDIRECT_POLICY_NEVER,
        )?;
        request.set(
            WINHTTP_OPTION_DISABLE_FEATURE,
            WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION,
        )?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0).map_err(unreachable)?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).map_err(unreachable)?;

        let status = status(&request)?;
        if status != OK {
            log::warn!("{host} answered with status {status}");
            return Err(Error::BadAnswer);
        }
        let mut body = Vec::new();
        let mut buffer = [0u8; 8192];
        loop {
            let mut read = 0;
            WinHttpReadData(
                request.0,
                buffer.as_mut_ptr().cast(),
                buffer.len() as u32,
                &mut read,
            )
            .map_err(unreachable)?;
            if read == 0 {
                return Ok(body);
            }
            body.extend_from_slice(&buffer[..read as usize]);
            if body.len() > limit {
                log::warn!("The answer from {host} is too long");
                return Err(Error::BadAnswer);
            }
            if started.elapsed() > PATIENCE {
                log::warn!("The answer from {host} takes too long");
                return Err(Error::Unreachable);
            }
        }
    }
}

fn status(request: &Handle) -> Result<u32> {
    let mut status = 0u32;
    let mut size = size_of::<u32>() as u32;
    unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut status).cast()),
            &mut size,
            std::ptr::null_mut(),
        )
    }?;
    Ok(status)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOST: &str = "api.open-meteo.com";
    const LONDON: &str = "/v1/forecast?latitude=51.51&longitude=-0.13&current=temperature_2m";

    #[test]
    #[ignore = "looks for a server that does not exist"]
    fn a_server_that_does_not_exist_is_unreachable() {
        // Reserved, so that no such name is ever given out.
        let answer = get("weather.invalid", "/", 100);
        assert!(matches!(answer, Err(Error::Unreachable)), "{answer:?}");
    }

    #[test]
    #[ignore = "asks the weather service about London"]
    fn fetches_within_its_limits() {
        let body = get(HOST, LONDON, 10_000).unwrap();
        assert!(body.starts_with(b"{"));
        let long = get(HOST, LONDON, 10);
        assert!(matches!(long, Err(Error::BadAnswer)), "{long:?}");
        let refused = get(HOST, "/v1/forecast?latitude=951&longitude=0", 10_000);
        assert!(matches!(refused, Err(Error::BadAnswer)), "{refused:?}");
    }
}
