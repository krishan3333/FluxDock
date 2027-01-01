//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! The keyboard layouts the user types with.

use windows::{
    core::{GUID, PCWSTR},
    Win32::{
        Foundation::{LPARAM, WPARAM},
        Globalization::{
            GetLocaleInfoEx, LCIDToLocaleName, LOCALE_SISO639LANGNAME2,
            LOCALE_SLOCALIZEDDISPLAYNAME,
        },
        System::{
            Com::{CoCreateInstance, CLSCTX_INPROC_SERVER},
            Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ},
            SystemServices::LOCALE_NAME_MAX_LENGTH,
        },
        UI::{
            Input::KeyboardAndMouse::{GetKeyboardLayout, GetKeyboardLayoutList, HKL},
            Shell::SHLoadIndirectString,
            TextServices::{
                CLSID_TF_InputProcessorProfiles, ITfInputProcessorProfileMgr,
                TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE, TF_IPPMF_FORSESSION,
                TF_PROFILETYPE_KEYBOARDLAYOUT,
            },
            WindowsAndMessaging::{
                GetForegroundWindow, GetWindowThreadProcessId, PostMessageW,
                WM_INPUTLANGCHANGEREQUEST,
            },
        },
    },
};

use super::com::ComGuard;
use crate::{
    gauges::Layout,
    utils::{Error, Result},
};

const KEYBOARDS: &str = "SYSTEM\\CurrentControlSet\\Control\\Keyboard Layouts";

/// Every installed layout once, in Windows' order.
pub fn installed() -> Vec<i64> {
    let count = unsafe { GetKeyboardLayoutList(None) }.max(0) as usize;
    let mut list = vec![HKL::default(); count];
    let count = unsafe { GetKeyboardLayoutList(Some(&mut list)) }.max(0) as usize;
    list.truncate(count);
    let mut ids: Vec<i64> = Vec::new();
    for layout in list {
        let id = layout.0 as isize as i64;
        // Windows may list one twice.
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    ids
}

/// The one that is typed with in the active window.
pub fn current() -> i64 {
    unsafe {
        let thread = GetWindowThreadProcessId(GetForegroundWindow(), None);
        GetKeyboardLayout(thread).0 as isize as i64
    }
}

/// Names layouts as Windows does. Asks the registry when two share a language.
pub fn describe(ids: &[i64]) -> Vec<Layout> {
    let named = ids.iter().map(|&id| {
        let name = about(id, LOCALE_SLOCALIZEDDISPLAYNAME);
        let code = about(id, LOCALE_SISO639LANGNAME2).unwrap_or_default();
        Layout {
            id,
            name: name.unwrap_or_else(|| format!("{:04X}", id & 0xffff)),
            code: code.to_uppercase(),
        }
    });
    tell_apart(named.collect(), keyboard_name)
}

/// Those that share the name of their language also say which keyboard it is.
fn tell_apart(mut layouts: Vec<Layout>, keyboard: impl Fn(i64) -> Option<String>) -> Vec<Layout> {
    let names: Vec<String> = layouts.iter().map(|layout| layout.name.clone()).collect();
    for layout in &mut layouts {
        if names.iter().filter(|name| **name == layout.name).count() > 1 {
            let number = || format!("{:04X}", (layout.id >> 16) & 0xffff);
            let keyboard = keyboard(layout.id).unwrap_or_else(number);
            layout.name = format!("{} · {keyboard}", layout.name);
        }
    }
    layouts
}

/// What Windows calls the keyboard of a layout, such as "French".
fn keyboard_name(id: i64) -> Option<String> {
    let key = format!("{KEYBOARDS}\\{}", registry_name(id)?);
    machine_text(&key, "Layout Display Name")
        .and_then(|text| indirect(&text))
        .or_else(|| machine_text(&key, "Layout Text"))
}

/// The high word names the keyboard. Variants such as Dvorak only have a number
/// there that leads to them in a long list, which is not worth reading.
fn registry_name(id: i64) -> Option<String> {
    let high = (id >> 16) & 0xffff;
    match high & 0xf000 {
        0xf000 => None,
        // An input method is named by the whole number.
        0xe000 => Some(format!("{:08X}", id & 0xffff_ffff)),
        _ => Some(format!("{high:08X}")),
    }
}

fn machine_text(key: &str, value: &str) -> Option<String> {
    let mut text = [0u16; 260];
    let mut size = size_of_val(&text) as u32;
    let (key, value) = (
        windows::core::HSTRING::from(key),
        windows::core::HSTRING::from(value),
    );
    let found = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            &key,
            &value,
            RRF_RT_REG_SZ,
            None,
            Some(text.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    found.ok().ok()?;
    until_zero(&text)
}

/// Looks up a text such as `@file.dll,-5` in the user's language.
fn indirect(text: &str) -> Option<String> {
    let mut found = [0u16; 260];
    let text = windows::core::HSTRING::from(text);
    unsafe { SHLoadIndirectString(&text, &mut found, None) }.ok()?;
    until_zero(&found)
}

fn until_zero(text: &[u16]) -> Option<String> {
    let length = text.iter().position(|&unit| unit == 0)?;
    (length > 0).then(|| String::from_utf16_lossy(&text[..length]))
}

/// Something about the language of a layout, which is its low word.
fn about(id: i64, what: u32) -> Option<String> {
    let mut locale = [0u16; LOCALE_NAME_MAX_LENGTH as usize];
    let mut text = [0u16; 128];
    unsafe {
        if LCIDToLocaleName((id & 0xffff) as u32, Some(&mut locale), 0) == 0 {
            return None;
        }
        GetLocaleInfoEx(PCWSTR(locale.as_ptr()), what, Some(&mut text));
    }
    until_zero(&text)
}

/// Types with this layout everywhere from now on, as Windows' own switcher does.
pub fn choose(id: i64) -> Result<()> {
    if !installed().contains(&id) {
        return Err(Error::Refused);
    }
    let _com = ComGuard::new();
    let (layout, none) = (id as isize, GUID::zeroed());
    unsafe {
        let profiles: ITfInputProcessorProfileMgr =
            CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)?;
        profiles.ActivateProfile(
            TF_PROFILETYPE_KEYBOARDLAYOUT,
            (id & 0xffff) as u16,
            &none,
            &none,
            HKL(layout as *mut _),
            TF_IPPMF_FORSESSION | TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE,
        )?;
        // For those who let each application have its own.
        let window = GetForegroundWindow();
        let _ = PostMessageW(
            Some(window),
            WM_INPUTLANGCHANGEREQUEST,
            WPARAM(0),
            LPARAM(layout),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const US: i64 = 0x0409_0409;
    const DVORAK: i64 = 0xf002_0409_u32 as i32 as i64;

    fn layout(id: i64, name: &str) -> Layout {
        Layout {
            id,
            name: name.into(),
            code: "ENG".into(),
        }
    }

    #[test]
    fn only_layouts_that_share_a_language_name_their_keyboard() {
        let list = vec![
            layout(US, "English"),
            layout(0x040c_040c, "French"),
            layout(DVORAK, "English"),
        ];
        let told = tell_apart(list, |id| (id == US).then(|| "US".into()));
        let names: Vec<_> = told.iter().map(|layout| layout.name.as_str()).collect();
        assert_eq!(names, ["English · US", "French", "English · F002"]);
    }

    #[test]
    fn the_keyboard_is_named_by_the_high_word() {
        assert_eq!(registry_name(US).unwrap(), "00000409");
        assert_eq!(registry_name(0x040c_0409).unwrap(), "0000040C");
        let pinyin = 0xe001_0804_u32 as i32 as i64;
        assert_eq!(registry_name(pinyin).unwrap(), "E0010804");
        assert_eq!(registry_name(DVORAK), None);
    }

    #[test]
    fn this_computer_has_a_keyboard() {
        let ids = installed();
        let layouts = describe(&ids);
        assert_eq!(layouts.len(), ids.len());
        assert!(layouts.iter().all(|layout| !layout.name.is_empty()));
        let us = describe(&[US]).remove(0);
        assert_eq!(us.code, "ENG");
        assert!(keyboard_name(US).is_some());
        assert!(choose(1).is_err());
    }
}
