//! Global shortcuts written as text, such as `Ctrl+Alt+Space`.

use crate::utils::Error;

/// A key combination in the form Windows registers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortcut {
    pub modifiers: u32,
    pub key: u32,
}

const ALT: u32 = 1;
const CTRL: u32 = 2;
const SHIFT: u32 = 4;
const WIN: u32 = 8;

const SPACE: u32 = 0x20;
const F1: u32 = 0x70;

impl std::str::FromStr for Shortcut {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self, Error> {
        let mut parts = text.split('+').rev();
        let key = parts.next().and_then(key_code).ok_or(Error::Shortcut)?;
        let mut modifiers = 0;
        for part in parts {
            modifiers |= match part {
                "Alt" => ALT,
                "Ctrl" => CTRL,
                "Shift" => SHIFT,
                "Win" => WIN,
                _ => return Err(Error::Shortcut),
            };
        }
        // Anything less would take an ordinary key away from every program.
        let safe = modifiers & (ALT | CTRL | WIN) != 0 || (F1..F1 + 24).contains(&key);
        safe.then_some(Self { modifiers, key })
            .ok_or(Error::Shortcut)
    }
}

fn key_code(name: &str) -> Option<u32> {
    if let [letter @ (b'A'..=b'Z' | b'0'..=b'9')] = name.as_bytes() {
        return Some(u32::from(*letter));
    }
    if name == "Space" {
        return Some(SPACE);
    }
    let number: u32 = name.strip_prefix('F')?.parse().ok()?;
    (1..=24).contains(&number).then(|| F1 + number - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_combinations() {
        let parse = |text: &str| text.parse::<Shortcut>().ok().map(|s| (s.modifiers, s.key));
        assert_eq!(parse("Alt+Shift+Space"), Some((ALT | SHIFT, 0x20)));
        assert_eq!(parse("Ctrl+Win+K"), Some((CTRL | WIN, 0x4B)));
        assert_eq!(parse("F9"), Some((0, 0x78)));
        assert_eq!(parse("Ctrl+F"), Some((CTRL, 0x46)));
    }

    #[test]
    fn refuses_what_would_break_typing_or_makes_no_sense() {
        for text in [
            "",
            "A",
            "Shift+A",
            "Space",
            "Ctrl",
            "Ctrl+",
            "Meta+A",
            "F25",
            "Ctrl+Enter",
        ] {
            assert!(text.parse::<Shortcut>().is_err(), "{text}");
        }
    }
}
