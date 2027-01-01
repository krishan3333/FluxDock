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
        WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_LOCATION, WINHTTP_QUERY_STATUS_CODE,
    },
};

use crate::utils::{Error, Result};

/// Says nothing about the user, the computer or this program.
const USER_AGENT: PCWSTR = w!("desktop-app/1.0");
/// For each step: finding the server, connecting, sending and every read.
const STEP_MS: i32 = 10_000;
/// For the answer as a whole, however slowly it trickles in.
const PATIENCE: Duration = Duration::from_secs(20);
/// The same for pictures, which can have many megabytes.
const LONG_PATIENCE: Duration = Duration::from_secs(120);
const OK: u32 = 200;
/// How often a server may say that something is elsewhere.
const MOST_MOVES: usize = 3;
const LONGEST_ADDRESS: usize = 4096;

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
    match ask(host, INTERNET_DEFAULT_HTTPS_PORT, path, limit, PATIENCE)? {
        Answer::Body(body) => Ok(body),
        Answer::Elsewhere(_) => {
            log::warn!("{host} answered with a redirect");
            Err(Error::BadAnswer)
        }
    }
}

/// Like `get`, for an address the user gave. Follows a few redirects, to
/// https only. The address may be a secret, so it is never written to the log.
pub fn get_address(address: &str, limit: usize) -> Result<Vec<u8>> {
    let mut at = Address::read(address).ok_or(Error::Address)?;
    for _ in 0..=MOST_MOVES {
        match ask(&at.host, at.port, &at.path, limit, PATIENCE)? {
            Answer::Body(body) => return Ok(body),
            Answer::Elsewhere(next) => at = at.follow(&next).ok_or(Error::BadAnswer)?,
        }
    }
    log::warn!("{} keeps sending elsewhere", at.host);
    Err(Error::BadAnswer)
}

/// The parts of an https address.
#[derive(Clone, Debug, PartialEq)]
struct Address {
    host: String,
    port: u16,
    /// With what is asked for, without what is only for a browser.
    path: String,
}

impl Address {
    fn read(text: &str) -> Option<Self> {
        let scheme = text.get(..8)?;
        if !scheme.eq_ignore_ascii_case("https://") || text.len() > LONGEST_ADDRESS {
            return None;
        }
        if text.contains(|c: char| c.is_whitespace() || c.is_control()) {
            return None;
        }
        let rest = text[8..].split('#').next()?;
        let end = rest.find(['/', '?']).unwrap_or(rest.len());
        let (place, path) = rest.split_at(end);
        let (host, port) = match place.rsplit_once(':') {
            Some((host, port)) => (host, port.parse().ok().filter(|port| *port != 0)?),
            None => (place, INTERNET_DEFAULT_HTTPS_PORT),
        };
        // A name and password would be for someone else's eyes.
        let plain = |c: char| c.is_alphanumeric() || c == '.' || c == '-';
        if host.is_empty() || !host.chars().all(plain) {
            return None;
        }
        Some(Self {
            host: host.to_owned(),
            port,
            path: if path.starts_with('/') {
                path.to_owned()
            } else {
                format!("/{path}")
            },
        })
    }

    /// Where a redirect from here leads, if that is somewhere safe.
    fn follow(&self, location: &str) -> Option<Self> {
        if location.starts_with("//") {
            Self::read(&format!("https:{location}"))
        } else if location.starts_with('/') {
            Some(Self {
                path: location.split('#').next()?.to_owned(),
                ..self.clone()
            })
        } else {
            Self::read(location)
        }
    }
}

enum Answer {
    Body(Vec<u8>),
    Elsewhere(String),
}

/// Like `get`, for something larger that may have moved: to another address on
/// one of these hosts, never anywhere else and never without encryption.
pub fn download(address: &str, hosts: &[&str], limit: usize) -> Result<Vec<u8>> {
    let mut address = address.to_owned();
    for _ in 0..=MOST_MOVES {
        let Some((host, path)) = on_host(&address, hosts) else {
            log::warn!("Refused to ask a server that is not on the list");
            return Err(Error::BadAnswer);
        };
        address = match ask(
            host,
            INTERNET_DEFAULT_HTTPS_PORT,
            path,
            limit,
            LONG_PATIENCE,
        )? {
            Answer::Body(body) => return Ok(body),
            Answer::Elsewhere(to) if to.starts_with('/') && !to.starts_with("//") => {
                format!("https://{host}{to}")
            }
            Answer::Elsewhere(to) => to,
        };
    }
    log::warn!("Was sent from server to server too often");
    Err(Error::BadAnswer)
}

/// The host, as written in the list, and the rest of an `https` address.
fn on_host<'a>(address: &'a str, hosts: &[&'a str]) -> Option<(&'a str, &'a str)> {
    let rest = address.strip_prefix("https://")?;
    let (host, path) = rest.split_at(rest.find('/')?);
    let host = hosts
        .iter()
        .find(|known| known.eq_ignore_ascii_case(host))?;
    path.bytes()
        .all(|byte| byte.is_ascii_graphic())
        .then_some((host, path))
}

fn ask(host: &str, port: u16, path: &str, limit: usize, patience: Duration) -> Result<Answer> {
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
        let connection = Handle::new(WinHttpConnect(session.0, &HSTRING::from(host), port, 0))?;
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
        if matches!(status, 301 | 302 | 303 | 307 | 308) {
            if let Some(next) = location(&request) {
                return Ok(Answer::Elsewhere(next));
            }
        }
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
                return Ok(Answer::Body(body));
            }
            body.extend_from_slice(&buffer[..read as usize]);
            if body.len() > limit {
                log::warn!("The answer from {host} is too long");
                return Err(Error::BadAnswer);
            }
            if started.elapsed() > patience {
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

fn location(request: &Handle) -> Option<String> {
    let mut text = [0u16; LONGEST_ADDRESS];
    let mut size = size_of_val(&text) as u32;
    unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_LOCATION,
            PCWSTR::null(),
            Some(text.as_mut_ptr().cast()),
            &mut size,
            std::ptr::null_mut(),
        )
    }
    .ok()?;
    let text = String::from_utf16(&text[..size as usize / 2]).ok()?;
    Some(text.trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn address(host: &str, port: u16, path: &str) -> Option<Address> {
        Some(Address {
            host: host.into(),
            port,
            path: path.into(),
        })
    }

    #[test]
    fn only_https_addresses_are_read() {
        let read = Address::read;
        assert_eq!(
            read("https://a.com/b?c=d#e"),
            address("a.com", 443, "/b?c=d")
        );
        assert_eq!(read("HTTPS://a.com"), address("a.com", 443, "/"));
        assert_eq!(read("https://a.com:8443?x"), address("a.com", 8443, "/?x"));
        for wrong in [
            "",
            "https://",
            "https:///a",
            "http://a.com/",
            "file:///c:/a",
            "https://me:secret@a.com/",
            "https://a.com:0/",
            "https://a.com:99999/",
            "https://a b.com/",
            "\u{e9}ttps://a.com/",
        ] {
            assert_eq!(read(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn redirects_stay_on_https() {
        let here = address("a.com", 8443, "/b").unwrap();
        assert_eq!(here.follow("/c?d"), address("a.com", 8443, "/c?d"));
        assert_eq!(here.follow("//b.org/c"), address("b.org", 443, "/c"));
        assert_eq!(here.follow("https://b.org/c"), address("b.org", 443, "/c"));
        assert_eq!(here.follow("http://b.org/c"), None);
        assert_eq!(here.follow("c.ics"), None);
    }

    #[test]
    fn only_the_listed_hosts_are_asked_and_only_encrypted() {
        let hosts = ["a.example", "b.example"];
        let found = |address| on_host(address, &hosts);
        assert_eq!(
            found("https://B.example/x?y=1"),
            Some(("b.example", "/x?y=1"))
        );
        for wrong in [
            "http://a.example/x",
            "https://a.example.evil.example/x",
            "https://a.example@evil.example/x",
            "https://a.example:444/x",
            "https://a.example",
            "https://a.example/x\r\ny",
            "file:///c:/x",
        ] {
            assert_eq!(found(wrong), None, "{wrong}");
        }
    }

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
