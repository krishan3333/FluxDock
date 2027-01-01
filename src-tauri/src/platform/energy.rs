//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! Windows' energy saver.

use std::{
    ffi::c_void,
    sync::{
        atomic::{AtomicI32, Ordering},
        Once,
    },
    thread,
    time::Duration,
};

use windows::{
    core::GUID,
    Win32::{
        Foundation::{ERROR_SUCCESS, HANDLE},
        System::Power::{
            PowerSettingRegisterNotification, DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS,
            POWERBROADCAST_SETTING,
        },
        UI::WindowsAndMessaging::{DEVICE_NOTIFY_CALLBACK, PBT_POWERSETTINGCHANGE},
    },
};

use super::wnf;
use crate::utils::Result;

/// `GUID_ENERGY_SAVER_STATUS`: 0 off, 1 standard, 2 high savings.
const STATUS: GUID = GUID::from_u128(0x550e8400_e29b_41d4_a716_446655440000);
/// What the switch in Windows' settings publishes: 1 on, 2 off.
const OVERRIDE: u64 = 0x41C6_013D_A3BC_3075;

const UNKNOWN: i32 = -1;
/// The last one Windows sent.
static LATEST: AtomicI32 = AtomicI32::new(UNKNOWN);

/// `None` on versions of Windows that do not tell.
pub fn is_on() -> Option<bool> {
    static ASK: Once = Once::new();
    ASK.call_once(|| {
        ask();
        // The first answer is already on its way.
        for _ in 0..10 {
            if LATEST.load(Ordering::Relaxed) != UNKNOWN {
                break;
            }
            thread::sleep(Duration::from_millis(5));
        }
    });
    saves(LATEST.load(Ordering::Relaxed))
}

fn saves(status: i32) -> Option<bool> {
    (status >= 0).then_some(status > 0)
}

pub fn set(on: bool) -> Result<()> {
    wnf::publish(OVERRIDE, &wanted(on).to_le_bytes())
}

fn wanted(on: bool) -> u32 {
    if on {
        1
    } else {
        2
    }
}

/// Windows then calls back at once and after every change, for the rest of the
/// program's life.
fn ask() {
    let call = Box::leak(Box::new(DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS {
        Callback: Some(on_change),
        Context: std::ptr::null_mut(),
    }));
    let mut registration = std::ptr::null_mut();
    let status = unsafe {
        PowerSettingRegisterNotification(
            &STATUS,
            DEVICE_NOTIFY_CALLBACK,
            HANDLE((&raw mut *call).cast()),
            &mut registration,
        )
    };
    if status != ERROR_SUCCESS {
        log::warn!("Could not follow energy saver: {}", status.0);
    }
}

unsafe extern "system" fn on_change(_: *const c_void, event: u32, setting: *const c_void) -> u32 {
    if event == PBT_POWERSETTINGCHANGE && !setting.is_null() {
        // SAFETY: Windows passes this structure along with this event.
        let setting = unsafe { &*setting.cast::<POWERBROADCAST_SETTING>() };
        if setting.PowerSetting == STATUS && setting.DataLength >= 4 {
            let status = unsafe { setting.Data.as_ptr().cast::<i32>().read_unaligned() };
            LATEST.store(status, Ordering::Relaxed);
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_level_of_saving_counts_as_on() {
        assert_eq!(
            [-1, 0, 1, 2].map(saves),
            [None, Some(false), Some(true), Some(true)]
        );
        assert_eq!([true, false].map(wanted), [1, 2]);
    }

    #[test]
    #[ignore = "reads whether energy saver is on"]
    fn reads_this_computer() {
        println!("energy saver: {:?}", is_on());
    }
}
