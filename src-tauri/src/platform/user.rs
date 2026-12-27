//! The signed-in user and how they like dates and times written.

use std::{fs, path::PathBuf};

use windows::{
    core::{w, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::{CloseHandle, LocalFree, ERROR_SUCCESS, HANDLE, HLOCAL},
        Globalization::{GetLocaleInfoEx, GetUserDefaultLocaleName, LOCALE_IMEASURE, LOCALE_ITIME},
        Security::{
            Authentication::Identity::{GetUserNameExW, NameDisplay},
            Authorization::ConvertSidToStringSidW,
            GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER,
        },
        System::{
            Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ},
            SystemInformation::GetLocalTime,
            Threading::{GetCurrentProcess, OpenProcessToken},
        },
    },
};

use crate::system::Region;

/// The full name of the account, or its short name when it has none.
pub fn display_name() -> String {
    let mut buffer = [0u16; 256];
    let mut length = buffer.len() as u32;
    let found =
        unsafe { GetUserNameExW(NameDisplay, Some(PWSTR(buffer.as_mut_ptr())), &mut length) };
    if found && length > 0 {
        return String::from_utf16_lossy(&buffer[..length as usize]);
    }
    std::env::var("USERNAME").unwrap_or_default()
}

/// The account picture as stored by Windows, if one was chosen.
pub fn picture() -> Option<Vec<u8>> {
    let key = HSTRING::from(format!(
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\AccountPicture\\Users\\{}",
        account_sid()?
    ));
    [w!("Image96"), w!("Image192"), w!("Image64")]
        .into_iter()
        .find_map(|size| fs::read(registry_path(&key, size)?).ok())
}

fn registry_path(key: &HSTRING, value: PCWSTR) -> Option<PathBuf> {
    let mut buffer = [0u16; 520];
    let mut size = size_of_val(&buffer) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key,
            value,
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    let characters = size as usize / 2; // Including the terminating zero.
    (status == ERROR_SUCCESS && characters > 1)
        .then(|| String::from_utf16_lossy(&buffer[..characters - 1]).into())
}

fn account_sid() -> Option<String> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).ok()?;
        // Eight-byte aligned, as the structure inside needs.
        let mut buffer = [0u64; 32];
        let mut length = 0;
        let read = GetTokenInformation(
            token,
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            size_of_val(&buffer) as u32,
            &mut length,
        );
        let _ = CloseHandle(token);
        read.ok()?;
        let user = &*buffer.as_ptr().cast::<TOKEN_USER>();
        let mut text = PWSTR::null();
        ConvertSidToStringSidW(user.User.Sid, &mut text).ok()?;
        let sid = text.to_string().ok();
        LocalFree(Some(HLOCAL(text.as_ptr().cast())));
        sid
    }
}

/// For the log, in a form that sorts well.
pub fn local_time() -> String {
    let now = unsafe { GetLocalTime() };
    format!(
        "{}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}",
        now.wYear, now.wMonth, now.wDay, now.wHour, now.wMinute, now.wSecond, now.wMilliseconds
    )
}

/// Settings > Time & language > Language & region > Regional format.
pub fn region() -> Region {
    let mut locale = [0u16; 85];
    let length = unsafe { GetUserDefaultLocaleName(&mut locale) }.max(1) as usize;
    // These two are answered with a digit.
    let is_one = |what| {
        let mut digit = [0u16; 4];
        let read = unsafe { GetLocaleInfoEx(PCWSTR::null(), what, Some(&mut digit)) };
        read > 0 && digit[0] == u16::from(b'1')
    };
    Region {
        locale: String::from_utf16_lossy(&locale[..length - 1]),
        hour24: is_one(LOCALE_ITIME),
        fahrenheit: is_one(LOCALE_IMEASURE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_this_account() {
        assert!(!display_name().is_empty());
        assert!(account_sid().unwrap().starts_with("S-1-"));
        assert!(region().locale.contains('-'));
    }
}
