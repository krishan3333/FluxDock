//! Wi-Fi networks nearby, and the radios. Connecting uses what Windows already
//! remembers about a network; passwords are left to Windows itself.

use windows::{
    core::{GUID, PCWSTR},
    Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState},
    Win32::{
        Foundation::{ERROR_ACCESS_DENIED, HANDLE, WIN32_ERROR},
        NetworkManagement::WiFi::{
            dot11_BSS_type_any, wlan_connection_mode_profile, wlan_interface_state_connected,
            wlan_intf_opcode_current_connection, WlanCloseHandle, WlanConnect, WlanDisconnect,
            WlanEnumInterfaces, WlanFreeMemory, WlanGetAvailableNetworkList, WlanOpenHandle,
            WlanQueryInterface, WlanScan, DOT11_SSID, WLAN_AVAILABLE_NETWORK,
            WLAN_AVAILABLE_NETWORK_CONNECTED, WLAN_AVAILABLE_NETWORK_HAS_PROFILE,
            WLAN_AVAILABLE_NETWORK_LIST, WLAN_CONNECTION_ATTRIBUTES, WLAN_CONNECTION_PARAMETERS,
            WLAN_INTERFACE_INFO, WLAN_INTERFACE_INFO_LIST,
        },
    },
};

use super::{com::ComGuard, media::wait};
use crate::{
    system::{RadioName, Radios, WifiNetwork},
    utils::{Error, Result},
};

/// Windows Vista and later.
const VERSION: u32 = 2;

fn check(status: u32) -> Result<()> {
    Ok(WIN32_ERROR(status).ok()?)
}

struct Client(HANDLE);

impl Drop for Client {
    fn drop(&mut self) {
        unsafe { WlanCloseHandle(self.0, None) };
    }
}

/// Memory that belongs to the Wi-Fi service.
struct Owned<T>(*mut T);

impl<T> Drop for Owned<T> {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { WlanFreeMemory(self.0.cast()) };
        }
    }
}

struct Found {
    network: WifiNetwork,
    profile: [u16; 256],
}

impl Client {
    fn open() -> Result<Self> {
        let mut client = Self(HANDLE::default());
        check(unsafe { WlanOpenHandle(VERSION, None, &mut 0, &mut client.0) })?;
        Ok(client)
    }

    fn adapters(&self) -> Result<Vec<GUID>> {
        let adapters = self.interfaces()?;
        Ok(adapters.iter().map(|one| one.InterfaceGuid).collect())
    }

    fn interfaces(&self) -> Result<Vec<WLAN_INTERFACE_INFO>> {
        let mut list = Owned::<WLAN_INTERFACE_INFO_LIST>(std::ptr::null_mut());
        check(unsafe { WlanEnumInterfaces(self.0, None, &mut list.0) })?;
        let interfaces = unsafe {
            let first = (&raw const (*list.0).InterfaceInfo).cast::<WLAN_INTERFACE_INFO>();
            std::slice::from_raw_parts(first, (*list.0).dwNumberOfItems as usize)
        };
        Ok(interfaces.to_vec())
    }

    /// The network an adapter is on. Asked of the adapter itself, which also
    /// answers when Windows keeps the list of networks to itself.
    fn current(&self, adapter: &GUID) -> Result<String> {
        let mut size = 0;
        let mut answer = Owned::<WLAN_CONNECTION_ATTRIBUTES>(std::ptr::null_mut());
        check(unsafe {
            WlanQueryInterface(
                self.0,
                adapter,
                wlan_intf_opcode_current_connection,
                None,
                &mut size,
                (&raw mut answer.0).cast(),
                None,
            )
        })?;
        Ok(unsafe { ssid(&(*answer.0).wlanAssociationAttributes.dot11Ssid) })
    }

    fn networks(&self, adapter: &GUID) -> Result<Vec<Found>> {
        let mut list = Owned::<WLAN_AVAILABLE_NETWORK_LIST>(std::ptr::null_mut());
        check(unsafe { WlanGetAvailableNetworkList(self.0, adapter, 0, None, &mut list.0) })?;
        let networks = unsafe {
            let first = (&raw const (*list.0).Network).cast::<WLAN_AVAILABLE_NETWORK>();
            std::slice::from_raw_parts(first, (*list.0).dwNumberOfItems as usize)
        };
        Ok(networks
            .iter()
            .map(|network| Found {
                network: WifiNetwork {
                    name: ssid(&network.dot11Ssid),
                    bars: bars(network.wlanSignalQuality),
                    secure: network.bSecurityEnabled.as_bool(),
                    known: network.dwFlags & WLAN_AVAILABLE_NETWORK_HAS_PROFILE != 0,
                    connected: network.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0,
                },
                profile: network.strProfileName,
            })
            .collect())
    }
}

fn ssid(name: &DOT11_SSID) -> String {
    let length = (name.uSSIDLength as usize).min(name.ucSSID.len());
    String::from_utf8_lossy(&name.ucSSID[..length]).into_owned()
}

/// The scale the network widget uses, from 0 to 5.
fn bars(quality: u32) -> u8 {
    quality.min(100).div_ceil(20) as u8
}

/// Connected first, then the ones Windows remembers, then by strength. A network
/// is listed once although Windows may report each of its kinds.
fn arrange(networks: impl IntoIterator<Item = WifiNetwork>) -> Vec<WifiNetwork> {
    let mut all: Vec<_> = networks
        .into_iter()
        .filter(|network| !network.name.is_empty())
        .collect();
    all.sort_by_key(|network| {
        (
            !network.connected,
            !network.known,
            std::cmp::Reverse(network.bars),
        )
    });
    let mut seen = Vec::new();
    all.retain(|network| {
        let new = !seen.contains(&network.name);
        seen.push(network.name.clone());
        new
    });
    all
}

/// `None` when Windows keeps them from desktop programs, because networks give
/// away where the computer is.
pub fn networks(scan: bool) -> Result<Option<Vec<WifiNetwork>>> {
    let client = Client::open()?;
    let mut all = Vec::new();
    for adapter in client.adapters()? {
        if scan {
            // The answer arrives over the next few seconds.
            unsafe { WlanScan(client.0, &adapter, None, None, None) };
        }
        match client.networks(&adapter) {
            Ok(found) => all.extend(found.into_iter().map(|found| found.network)),
            Err(Error::Native(error)) if error.code() == ERROR_ACCESS_DENIED.to_hresult() => {
                return Ok(None);
            }
            // The adapter is switched off.
            Err(error) => log::debug!("No list of networks: {error}"),
        }
    }
    Ok(Some(arrange(all)))
}

/// Starts connecting to a network Windows remembers.
pub fn connect(name: &str) -> Result<()> {
    let client = Client::open()?;
    for adapter in client.adapters()? {
        let found = client.networks(&adapter)?;
        let known = found
            .iter()
            .find(|found| found.network.name == name && found.network.known);
        if let Some(found) = known {
            let request = WLAN_CONNECTION_PARAMETERS {
                wlanConnectionMode: wlan_connection_mode_profile,
                strProfile: PCWSTR(found.profile.as_ptr()),
                dot11BssType: dot11_BSS_type_any,
                ..Default::default()
            };
            return check(unsafe { WlanConnect(client.0, &adapter, &request, None) });
        }
    }
    Err(Error::UnknownNetwork)
}

/// Leaves the network. Windows does not join it again by itself until asked.
pub fn disconnect() -> Result<()> {
    let client = Client::open()?;
    for adapter in client.interfaces()? {
        if adapter.isState == wlan_interface_state_connected {
            check(unsafe { WlanDisconnect(client.0, &adapter.InterfaceGuid, None) })?;
        }
    }
    Ok(())
}

/// The network this computer is on, with or without internet. It has an empty
/// name when Windows does not want to give that away. An error when it cannot
/// be told now, such as on a computer without Wi-Fi.
pub fn joined() -> Result<Option<String>> {
    let client = Client::open()?;
    let adapters = client.interfaces()?;
    if adapters.is_empty() {
        return Err(Error::UnknownNetwork);
    }
    let on = adapters
        .iter()
        .find(|adapter| adapter.isState == wlan_interface_state_connected);
    Ok(on.map(|adapter| client.current(&adapter.InterfaceGuid).unwrap_or_default()))
}

fn each_radio(mut visit: impl FnMut(RadioName, &Radio) -> Result<()>) -> Result<()> {
    let _com = ComGuard::multithreaded();
    let radios = wait(Radio::GetRadiosAsync()?)?;
    for index in 0..radios.Size()? {
        let radio = radios.GetAt(index)?;
        let name = match radio.Kind()? {
            RadioKind::WiFi => RadioName::Wifi,
            RadioKind::Bluetooth => RadioName::Bluetooth,
            _ => continue,
        };
        visit(name, &radio)?;
    }
    Ok(())
}

pub fn radios() -> Result<Radios> {
    let mut found = Radios::default();
    each_radio(|name, radio| {
        let on = Some(radio.State()? == RadioState::On);
        match name {
            RadioName::Wifi => found.wifi = on,
            RadioName::Bluetooth => found.bluetooth = on,
        }
        Ok(())
    })?;
    Ok(found)
}

pub fn switch_radio(wanted: RadioName, on: bool) -> Result<()> {
    let state = if on { RadioState::On } else { RadioState::Off };
    each_radio(|name, radio| {
        if name == wanted && wait(radio.SetStateAsync(state)?)? != RadioAccessStatus::Allowed {
            return Err(Error::Refused);
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn network(name: &str, bars: u8, known: bool, connected: bool) -> WifiNetwork {
        WifiNetwork {
            name: name.into(),
            bars,
            secure: true,
            known,
            connected,
        }
    }

    #[test]
    fn lists_each_network_once_with_useful_ones_first() {
        let list = arrange([
            network("Cafe", 5, false, false),
            network("", 5, false, false),
            network("Home", 3, false, false),
            network("Home", 3, true, true),
            network("Office", 2, true, false),
            network("Cafe", 1, false, false),
        ]);
        let names: Vec<_> = list.iter().map(|network| network.name.as_str()).collect();
        assert_eq!(names, ["Home", "Office", "Cafe"]);
        assert!(list[0].connected);
        assert_eq!(list[2].bars, 5);
    }

    #[test]
    #[ignore = "needs a radio"]
    fn reads_the_real_radios_and_networks() {
        let radios = radios().unwrap();
        assert!(radios.wifi.is_some() || radios.bluetooth.is_some());
        let networks = networks(false).unwrap();
        println!(
            "{radios:?}, {:?} networks",
            networks.map(|networks| networks.len())
        );
        let joined = joined().unwrap();
        println!(
            "joined: {}, named: {}",
            joined.is_some(),
            joined.is_some_and(|name| !name.is_empty())
        );
        assert!(matches!(
            connect("no such network"),
            Err(Error::UnknownNetwork)
        ));
    }

    #[test]
    fn strength_covers_the_whole_scale() {
        assert_eq!([0, 1, 20, 21, 100, 900].map(bars), [0, 1, 1, 2, 5, 5]);
    }
}
