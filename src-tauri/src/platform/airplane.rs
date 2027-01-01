//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! Airplane mode, through the object behind Windows' own switch.

use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

use super::com::ComGuard;
use crate::utils::Result;

/// `None` when this computer has no radios to silence.
pub fn is_on() -> Option<bool> {
    let _com = ComGuard::multithreaded();
    let (mut radios, mut policy, mut reason) = (0, 0, 0);
    unsafe {
        let manager = manager().ok()?;
        manager
            .GetSystemRadioState(&mut radios, &mut policy, &mut reason)
            .ok()
            .ok()?;
    }
    Some(radios == 0)
}

pub fn set(on: bool) -> Result<()> {
    let _com = ComGuard::multithreaded();
    Ok(unsafe { manager()?.SetSystemRadioState((!on).into()) }.ok()?)
}

fn manager() -> windows::core::Result<service::IRadioManager> {
    unsafe { CoCreateInstance(&service::RADIO_MANAGEMENT, None, CLSCTX_ALL) }
}

#[allow(non_snake_case)] // As Windows calls them.
mod service {
    use std::ffi::c_void;
    use windows::core::{interface, IUnknown, IUnknown_Vtbl, GUID, HRESULT};

    pub const RADIO_MANAGEMENT: GUID = GUID::from_u128(0x581333f6_28db_41be_bc7a_ff201f12f3f6);

    /// Not documented. The first two only hold their place.
    #[interface("db3afbfb-08e6-46c6-aa70-bf9a34c30ab7")]
    pub unsafe trait IRadioManager: IUnknown {
        fn IsRMSupported(&self, supported: *mut u32) -> HRESULT;
        fn GetUIRadioInstances(&self, instances: *mut *mut c_void) -> HRESULT;
        pub fn GetSystemRadioState(
            &self,
            on: *mut i32,
            policy: *mut i32,
            reason: *mut i32,
        ) -> HRESULT;
        pub fn SetSystemRadioState(&self, on: i32) -> HRESULT;
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "reads whether airplane mode is on"]
    fn reads_this_computer() {
        println!("airplane mode: {:?}", super::is_on());
    }
}
