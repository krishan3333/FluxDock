//! How the computer is connected, reported by Windows when it changes.

use windows::Networking::Connectivity::{
    NetworkConnectivityLevel, NetworkInformation, NetworkStatusChangedEventHandler,
};

use super::com::ComGuard;
use crate::{
    system::{Network, NetworkKind},
    utils::Result,
};

// Interface types assigned by IANA.
const ETHERNET: u32 = 6;
const WIFI: u32 = 71;
const CELLULAR: [u32; 2] = [243, 244];

/// Calls back on a background thread for the rest of the program's life.
pub fn watch(on_change: impl Fn() + Send + Sync + 'static) -> Result<()> {
    let _com = ComGuard::multithreaded();
    NetworkInformation::NetworkStatusChanged(&NetworkStatusChangedEventHandler::new(move |_| {
        on_change();
        Ok(())
    }))?;
    Ok(())
}

/// `None` when there is no connection at all.
pub fn current() -> Option<Network> {
    let _com = ComGuard::multithreaded();
    let profile = NetworkInformation::GetInternetConnectionProfile().ok()?;
    let level = profile.GetNetworkConnectivityLevel().ok()?;
    if level == NetworkConnectivityLevel::None {
        return None;
    }
    let interface = profile
        .NetworkAdapter()
        .and_then(|adapter| adapter.IanaInterfaceType())
        .unwrap_or_default();
    Some(Network {
        kind: match interface {
            WIFI => NetworkKind::Wifi,
            ETHERNET => NetworkKind::Ethernet,
            other if CELLULAR.contains(&other) => NetworkKind::Cellular,
            _ => NetworkKind::Other,
        },
        name: profile
            .ProfileName()
            .map(|name| name.to_string())
            .unwrap_or_default(),
        internet: level == NetworkConnectivityLevel::InternetAccess,
        // Only radios report bars.
        signal: profile.GetSignalBars().and_then(|bars| bars.Value()).ok(),
    })
}
