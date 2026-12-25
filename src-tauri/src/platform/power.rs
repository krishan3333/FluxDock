//! Battery level and charger, reported by Windows when they change.

use windows::Win32::{
    Foundation::{HANDLE, HWND},
    System::{
        Power::{GetSystemPowerStatus, RegisterPowerSettingNotification, SYSTEM_POWER_STATUS},
        SystemServices::{GUID_ACDC_POWER_SOURCE, GUID_BATTERY_PERCENTAGE_REMAINING},
    },
    UI::WindowsAndMessaging::DEVICE_NOTIFY_WINDOW_HANDLE,
};

use crate::island::Battery;

const NO_BATTERY: u8 = 128;
const UNKNOWN: u8 = 255;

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

/// `None` on computers without a battery.
pub fn battery() -> Option<Battery> {
    let mut status = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut status) }.ok()?;
    let known = status.BatteryFlag != UNKNOWN && status.BatteryFlag & NO_BATTERY == 0;
    (known && status.BatteryLifePercent <= 100).then_some(Battery {
        percent: status.BatteryLifePercent,
        plugged_in: status.ACLineStatus == 1,
    })
}
