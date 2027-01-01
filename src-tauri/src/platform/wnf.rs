//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! The notification states Windows' own switches use among themselves. They are
//! not documented, so only a few whose meaning is known are read or published.

use std::ffi::c_void;

use crate::utils::{Error, Result};

windows_core::link!("ntdll.dll" "system" fn NtQueryWnfStateData(
    name: *const u64, kind: *const c_void, scope: *const c_void,
    stamp: *mut u32, buffer: *mut c_void, size: *mut u32) -> i32);
windows_core::link!("ntdll.dll" "system" fn NtUpdateWnfStateData(
    name: *const u64, buffer: *const c_void, size: u32, kind: *const c_void,
    scope: *const c_void, stamp: u32, check: u32) -> i32);

/// A state that is one number; `None` when Windows has not set it.
pub fn number(name: u64) -> Option<u32> {
    let (mut stamp, mut buffer) = (0, [0u8; 4]);
    let mut size = buffer.len() as u32;
    let status = unsafe {
        NtQueryWnfStateData(
            &name,
            std::ptr::null(),
            std::ptr::null(),
            &mut stamp,
            buffer.as_mut_ptr().cast(),
            &mut size,
        )
    };
    (status >= 0 && size as usize >= buffer.len()).then(|| u32::from_le_bytes(buffer))
}

pub fn publish(name: u64, data: &[u8]) -> Result<()> {
    let buffer = if data.is_empty() {
        std::ptr::null()
    } else {
        data.as_ptr().cast()
    };
    let status = unsafe {
        NtUpdateWnfStateData(
            &name,
            buffer,
            data.len() as u32,
            std::ptr::null(),
            std::ptr::null(),
            0,
            0,
        )
    };
    if status < 0 {
        log::warn!("Windows refused a change: {status:#x}");
        return Err(Error::Refused);
    }
    Ok(())
}
