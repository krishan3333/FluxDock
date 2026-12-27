//! Brightness of the built-in screen, through WMI as Windows documents it.
//! Screens on a cable are not listed there.

use windows::{
    core::{w, IUnknown, Param, BSTR, PCWSTR},
    Win32::System::{
        Com::{
            CoCreateInstance, CoSetProxyBlanket, CLSCTX_INPROC_SERVER, EOAC_NONE,
            RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE,
        },
        Variant::VARIANT,
        Wmi::{
            IWbemClassObject, IWbemLocator, IWbemServices, WbemLocator,
            WBEM_FLAG_CONNECT_USE_MAX_WAIT, WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY,
            WBEM_FLAG_RETURN_WBEM_COMPLETE,
        },
    },
};

use super::com::ComGuard;
use crate::utils::{Error, Result};

const AUTHN_WINNT: u32 = 10;
const AUTHZ_NONE: u32 = 0;
const ANSWER_MS: i32 = 3000;

/// Percent, or `None` when no screen lets programs change it.
pub fn level() -> Option<u8> {
    let _com = ComGuard::multithreaded();
    let screen = connect()
        .and_then(|services| first(&services, "WmiMonitorBrightness"))
        .inspect_err(|error| log::debug!("No brightness to read: {error}"))
        .ok()??;
    let level = u16::try_from(&get(&screen, w!("CurrentBrightness")).ok()?).ok()?;
    Some(level.min(100) as u8)
}

pub fn set_level(percent: u8) -> Result<()> {
    let _com = ComGuard::multithreaded();
    let services = connect()?;
    // Windows reports an error rather than nothing when there is none.
    let Ok(Some(screen)) = first(&services, "WmiMonitorBrightnessMethods") else {
        return Err(Error::Brightness);
    };
    let path = BSTR::try_from(&get(&screen, w!("__PATH"))?)?;
    unsafe {
        let mut class = None;
        services.GetObject(
            &BSTR::from("WmiMonitorBrightnessMethods"),
            WBEM_FLAG_RETURN_WBEM_COMPLETE,
            None,
            Some(&mut class),
            None,
        )?;
        let mut signature = None;
        class.ok_or(Error::Brightness)?.GetMethod(
            w!("WmiSetBrightness"),
            0,
            &mut signature,
            std::ptr::null_mut(),
        )?;
        let input = signature.ok_or(Error::Brightness)?.SpawnInstance(0)?;
        input.Put(w!("Timeout"), 0, &VARIANT::from(0i32), 0)?;
        input.Put(w!("Brightness"), 0, &VARIANT::from(percent.min(100)), 0)?;
        services.ExecMethod(
            &path,
            &BSTR::from("WmiSetBrightness"),
            WBEM_FLAG_RETURN_WBEM_COMPLETE,
            None,
            &input,
            None,
            None,
        )?;
    }
    Ok(())
}

fn connect() -> windows::core::Result<IWbemServices> {
    unsafe {
        let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
        let nothing = BSTR::new();
        let services = locator.ConnectServer(
            &BSTR::from("ROOT\\WMI"),
            &nothing,
            &nothing,
            &nothing,
            WBEM_FLAG_CONNECT_USE_MAX_WAIT.0,
            &nothing,
            None,
        )?;
        act_as_user(&services)?;
        Ok(services)
    }
}

/// The provider answers only to calls made in the name of the user. This counts
/// for the given interface alone, not for others of the same object.
fn act_as_user(proxy: impl Param<IUnknown>) -> windows::core::Result<()> {
    unsafe {
        CoSetProxyBlanket(
            proxy,
            AUTHN_WINNT,
            AUTHZ_NONE,
            PCWSTR::null(),
            RPC_C_AUTHN_LEVEL_CALL,
            RPC_C_IMP_LEVEL_IMPERSONATE,
            None,
            EOAC_NONE,
        )
    }
}

fn first(services: &IWbemServices, class: &str) -> windows::core::Result<Option<IWbemClassObject>> {
    unsafe {
        let found = services.ExecQuery(
            &BSTR::from("WQL"),
            &BSTR::from(format!("SELECT * FROM {class} WHERE Active = TRUE")),
            WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
            None,
        )?;
        act_as_user(&found)?;
        let mut screen = [None];
        let mut count = 0;
        found.Next(ANSWER_MS, &mut screen, &mut count).ok()?;
        let [screen] = screen;
        Ok(screen)
    }
}

fn get(object: &IWbemClassObject, name: PCWSTR) -> windows::core::Result<VARIANT> {
    let mut value = VARIANT::default();
    unsafe { object.Get(name, 0, &mut value, None, None)? };
    Ok(value)
}

#[cfg(test)]
mod tests {
    use std::{thread, time::Duration};

    use super::*;

    /// Moves the brightness by one percent and back. Needs a built-in screen.
    #[test]
    #[ignore = "changes the brightness for a moment"]
    fn changes_the_brightness_and_back() {
        let before = level().expect("no built-in screen");
        let other = if before >= 50 { before - 1 } else { before + 1 };
        let changed = set_level(other).map(|()| settles_at(other));
        let restored = set_level(before).map(|()| settles_at(before));
        assert!(changed.unwrap(), "did not change to {other}");
        assert!(restored.unwrap(), "did not go back to {before}");
    }

    fn settles_at(percent: u8) -> bool {
        (0..20).any(|_| {
            thread::sleep(Duration::from_millis(50));
            level() == Some(percent)
        })
    }
}
