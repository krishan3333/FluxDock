//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! What this computer shares: its connection with other devices, and files with
//! those nearby.

use windows::Networking::{
    Connectivity::NetworkInformation,
    NetworkOperators::{
        NetworkOperatorTetheringManager as Manager, TetheringCapability, TetheringOperationalState,
    },
};

use super::{com::ComGuard, registry};
use crate::utils::{Error, Result};

const DEVICES: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\CDP";
const NEARBY: &str = "NearShareChannelUserAuthzPolicy";
/// Only with the user's own devices, which is what Windows' switch turns on.
const MY_DEVICES: u32 = 1;

fn hotspot() -> Option<Manager> {
    let connection = NetworkInformation::GetInternetConnectionProfile().ok()?;
    let able = Manager::GetTetheringCapabilityFromConnectionProfile(&connection).ok()?;
    (able == TetheringCapability::Enabled)
        .then(|| Manager::CreateFromConnectionProfile(&connection).ok())?
}

/// `None` when this computer, or its connection, cannot be shared.
pub fn hotspot_is_on() -> Option<bool> {
    let _com = ComGuard::multithreaded();
    Some(hotspot()?.TetheringOperationalState().ok()? == TetheringOperationalState::On)
}

/// Starting one takes Windows a few seconds, which this does not wait for.
pub fn set_hotspot(on: bool) -> Result<()> {
    let _com = ComGuard::multithreaded();
    let hotspot = hotspot().ok_or(Error::Control("This connection cannot be shared"))?;
    if on {
        hotspot.StartTetheringAsync()?;
    } else {
        hotspot.StopTetheringAsync()?;
    }
    Ok(())
}

/// Windows leaves the value out until it is turned on for the first time.
pub fn nearby_is_on() -> bool {
    registry::number(DEVICES, NEARBY).is_some_and(|who| who != 0)
}

pub fn set_nearby(on: bool) -> Result<()> {
    registry::set_number(DEVICES, NEARBY, if on { MY_DEVICES } else { 0 })
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "reads what is shared"]
    fn reads_this_computer() {
        println!(
            "hotspot: {:?}, nearby: {}",
            super::hotspot_is_on(),
            super::nearby_is_on()
        );
    }
}
