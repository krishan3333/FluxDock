//! Addresses for what is typed into the launcher.

use serde::Deserialize;

use super::{Error, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Place {
    Google,
    Bing,
    DuckDuckGo,
    /// The search of File Explorer.
    Files,
    /// The text is an address already, such as `example.com`.
    Site,
}

/// Leaves only characters that mean nothing in an address.
pub fn encode(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    for byte in text.trim().bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            encoded.push(byte.into());
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

/// What to open. The result always begins with a scheme from this list, so that
/// nothing typed can start a program.
pub fn address(place: Place, text: &str) -> Result<String> {
    let text = text.trim();
    if text.is_empty() {
        return Err(Error::Address);
    }
    Ok(match place {
        Place::Google => format!("https://www.google.com/search?q={}", encode(text)),
        Place::Bing => format!("https://www.bing.com/search?q={}", encode(text)),
        Place::DuckDuckGo => format!("https://duckduckgo.com/?q={}", encode(text)),
        Place::Files => format!("search-ms:query={}", encode(text)),
        Place::Site => site(text)?,
    })
}

fn site(text: &str) -> Result<String> {
    let lower = text.to_ascii_lowercase();
    let (scheme, rest) = match lower.split_once("://") {
        Some((scheme @ ("http" | "https"), _)) => (scheme.to_owned(), &text[scheme.len() + 3..]),
        Some(_) => return Err(Error::Address),
        None => ("https".to_owned(), text),
    };
    let strange = |c: char| c.is_whitespace() || c.is_control() || "\"<>\\^`{|}".contains(c);
    if rest.is_empty() || rest.starts_with('/') || rest.contains(strange) {
        return Err(Error::Address);
    }
    Ok(format!("{scheme}://{rest}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn searches_are_encoded() {
        let google = address(Place::Google, " c++ & \u{e9} ").unwrap();
        assert_eq!(
            google,
            "https://www.google.com/search?q=c%2B%2B%20%26%20%C3%A9"
        );
        let files = address(Place::Files, "a&crumb=location:\\\\server").unwrap();
        assert_eq!(files, "search-ms:query=a%26crumb%3Dlocation%3A%5C%5Cserver");
        assert!(address(Place::Bing, "  ").is_err());
    }

    #[test]
    fn sites_open_only_in_a_browser() {
        let site = |text| address(Place::Site, text).ok();
        assert_eq!(
            site("example.com/a?b=c").as_deref(),
            Some("https://example.com/a?b=c")
        );
        assert_eq!(
            site("HTTP://Example.com").as_deref(),
            Some("http://Example.com")
        );
        for text in [
            "file://c:/a.exe",
            "ms-settings://x",
            "a b.com",
            "https://",
            "//server/a",
            "a\"b",
        ] {
            assert_eq!(site(text), None, "{text}");
        }
        assert_eq!(site("c:\\a.exe"), None);
    }
}
