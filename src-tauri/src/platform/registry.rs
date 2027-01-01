//! The few values the dock reads from and writes to the user's own registry.

use std::mem::size_of;

use windows::{
    core::{HSTRING, PWSTR},
    Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR},
        System::Registry::{
            RegCloseKey, RegDeleteKeyValueW, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW,
            RegSetKeyValueW, HKEY, HKEY_CURRENT_USER, KEY_READ, REG_BINARY, REG_DWORD,
            REG_ROUTINE_FLAGS, REG_SZ, REG_VALUE_TYPE, RRF_RT_REG_BINARY, RRF_RT_REG_DWORD,
            RRF_RT_REG_QWORD, RRF_RT_REG_SZ,
        },
    },
};

use crate::utils::Result;

fn read(key: &str, name: &str, kind: REG_ROUTINE_FLAGS, buffer: &mut [u8]) -> Option<usize> {
    let mut size = buffer.len() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(key),
            &HSTRING::from(name),
            kind,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    (status == ERROR_SUCCESS).then_some(size as usize)
}

pub fn number(key: &str, name: &str) -> Option<u32> {
    let mut buffer = [0; size_of::<u32>()];
    read(key, name, RRF_RT_REG_DWORD, &mut buffer)?;
    Some(u32::from_le_bytes(buffer))
}

pub fn long_number(key: &str, name: &str) -> Option<u64> {
    let mut buffer = [0; size_of::<u64>()];
    read(key, name, RRF_RT_REG_QWORD, &mut buffer)?;
    Some(u64::from_le_bytes(buffer))
}

pub fn binary(key: &str, name: &str) -> Option<Vec<u8>> {
    let mut buffer = vec![0; 8192];
    let size = read(key, name, RRF_RT_REG_BINARY, &mut buffer)?;
    buffer.truncate(size);
    Some(buffer)
}

pub fn text(key: &str, name: &str) -> Option<String> {
    let mut buffer = [0; 4096];
    let size = read(key, name, RRF_RT_REG_SZ, &mut buffer)?;
    let units: Vec<u16> = buffer[..size]
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .take_while(|&unit| unit != 0)
        .collect();
    Some(String::from_utf16_lossy(&units))
}

/// The names of the keys directly below this one.
pub fn subkeys(key: &str) -> Vec<String> {
    let mut names = Vec::new();
    unsafe {
        let mut open = HKEY::default();
        let path = HSTRING::from(key);
        if RegOpenKeyExW(HKEY_CURRENT_USER, &path, None, KEY_READ, &mut open) != ERROR_SUCCESS {
            return names;
        }
        // Longer names are not possible.
        let mut name = [0; 256];
        loop {
            let mut length = name.len() as u32;
            let status = RegEnumKeyExW(
                open,
                names.len() as u32,
                Some(PWSTR(name.as_mut_ptr())),
                &mut length,
                None,
                None,
                None,
                None,
            );
            if status != ERROR_SUCCESS {
                break;
            }
            names.push(String::from_utf16_lossy(&name[..length as usize]));
        }
        let _ = RegCloseKey(open);
    }
    names
}

fn write(key: &str, name: &str, kind: REG_VALUE_TYPE, data: &[u8]) -> Result<()> {
    check(unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(key),
            &HSTRING::from(name),
            kind.0,
            Some(data.as_ptr().cast()),
            data.len() as u32,
        )
    })
}

pub fn set_text(key: &str, name: &str, value: &str) -> Result<()> {
    let units = value.encode_utf16().chain([0]);
    let data: Vec<u8> = units.flat_map(u16::to_le_bytes).collect();
    write(key, name, REG_SZ, &data)
}

pub fn set_number(key: &str, name: &str, value: u32) -> Result<()> {
    write(key, name, REG_DWORD, &value.to_le_bytes())
}

pub fn set_binary(key: &str, name: &str, value: &[u8]) -> Result<()> {
    write(key, name, REG_BINARY, value)
}

/// Deleting something that is not there succeeds.
pub fn delete(key: &str, name: &str) -> Result<()> {
    let status =
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name)) };
    if status == ERROR_FILE_NOT_FOUND {
        return Ok(());
    }
    check(status)
}

fn check(status: WIN32_ERROR) -> Result<()> {
    Ok(status.ok()?)
}
