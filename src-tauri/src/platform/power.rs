//! Battery level and charger, reported by Windows when they change.

use windows::{
    core::GUID,
    Win32::{
        Foundation::{HANDLE, HWND},
        System::{
            Power::{GetSystemPowerStatus, RegisterPowerSettingNotification, SYSTEM_POWER_STATUS},
            SystemServices::{GUID_ACDC_POWER_SOURCE, GUID_BATTERY_PERCENTAGE_REMAINING},
        },
        UI::WindowsAndMessaging::DEVICE_NOTIFY_WINDOW_HANDLE,
    },
};

use crate::{island::Battery, system::BatteryDetails};

const NO_BATTERY: u8 = 128;
const UNKNOWN: u8 = 255;
const CHARGING: u8 = 8;

/// Sends `WM_POWERBROADCAST` to the window from now on. The registration ends
/// with the window.
pub fn notify(window: HWND) {
    for setting in [GUID_ACDC_POWER_SOURCE, GUID_BATTERY_PERCENTAGE_REMAINING] {
        let registered = unsafe {
            RegisterPowerSettingNotification(
                HANDLE(window.0),
                &setting,
                DEVICE_NOTIFY_WINDOW_HANDLE,
            )
        };
        if let Err(error) = registered {
            log::warn!("Could not watch the battery: {error}");
        }
    }
}

/// Whether a change that arrives with `WM_POWERBROADCAST` is one of these.
pub fn is_battery(setting: &GUID) -> bool {
    [GUID_ACDC_POWER_SOURCE, GUID_BATTERY_PERCENTAGE_REMAINING].contains(setting)
}

fn status() -> Option<SYSTEM_POWER_STATUS> {
    let mut status = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut status) }.ok()?;
    let known = status.BatteryFlag != UNKNOWN && status.BatteryFlag & NO_BATTERY == 0;
    (known && status.BatteryLifePercent <= 100).then_some(status)
}

/// `None` on computers without a battery.
pub fn battery() -> Option<Battery> {
    status().map(|status| Battery {
        percent: status.BatteryLifePercent,
        plugged_in: status.ACLineStatus == 1,
    })
}

pub fn battery_details() -> Option<BatteryDetails> {
    status().map(|status| BatteryDetails {
        charging: status.BatteryFlag & CHARGING != 0,
        saver: status.SystemStatusFlag == 1,
        // Windows needs a few minutes on battery before it knows.
        seconds_left: (status.BatteryLifeTime != u32::MAX).then_some(status.BatteryLifeTime),
    })
}
