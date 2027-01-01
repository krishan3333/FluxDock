//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! Paired Bluetooth devices: which there are, when they come and go, and
//! connecting headphones and speakers.
//!
//! Windows lets no program connect a device in general. The driver for
//! Bluetooth sound takes such a request, though; mice, keyboards and the like
//! connect by themselves when they are used.

use std::{
    collections::HashMap,
    mem::size_of,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, PoisonError,
    },
};

use windows::{
    core::{w, Ref, GUID, HSTRING, PCWSTR},
    Devices::{
        Bluetooth::{BluetoothConnectionStatus, BluetoothDevice, BluetoothLEDevice},
        Enumeration::{DeviceInformation, DeviceInformationUpdate, DeviceWatcher},
    },
    Foundation::TypedEventHandler,
    Win32::{
        Devices::{
            Bluetooth::{
                BluetoothFindDeviceClose, BluetoothFindFirstDevice, BluetoothFindNextDevice,
                BLUETOOTH_DEVICE_INFO, BLUETOOTH_DEVICE_SEARCH_PARAMS,
            },
            DeviceAndDriverInstallation::{
                CM_Get_DevNode_PropertyW, CM_Get_Device_ID_ListW, CM_Get_Device_ID_List_SizeW,
                CM_Get_Device_Interface_ListW, CM_Get_Device_Interface_List_SizeW,
                CM_Locate_DevNodeW, CM_GETIDLIST_FILTER_ENUMERATOR, CM_GETIDLIST_FILTER_PRESENT,
                CM_GET_DEVICE_INTERFACE_LIST_PRESENT, CM_LOCATE_DEVNODE_NORMAL, CR_SUCCESS,
            },
            Properties::{DEVPROPTYPE, DEVPROP_TYPE_BYTE},
        },
        Foundation::{CloseHandle, DEVPROPKEY, GENERIC_READ, GENERIC_WRITE},
        Storage::FileSystem::{
            CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
        },
        System::IO::DeviceIoControl,
    },
};

use super::{com::ComGuard, media::wait, screen::text};
use crate::{
    controls::BluetoothDevice as Device,
    utils::{Error, Result},
};

/// What Windows knows about the charge of a device; also in its own settings.
const BATTERY: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5),
    pid: 2,
};
/// Where Windows lists the parts of Bluetooth devices.
const PARTS: [PCWSTR; 3] = [w!("BTHENUM"), w!("BTHHFENUM"), w!("BTHLE")];

/// Windows also talks to unpaired ones nearby for a moment.
const PAIRED: &str = "System.Devices.Aep.IsPaired:=System.StructuredQueryType.Boolean#True";

const AUDIO_FILTERS: GUID = GUID::from_u128(0x6994ad04_93ef_11d0_a3cc_00a0c9223196);

/// `KSPROPERTY` from `ks.h`, which the bindings leave out.
#[repr(C)]
struct Property {
    set: GUID,
    id: u32,
    flags: u32,
}

/// `KSPROPSETID_BtAudio`, with its two requests.
const BLUETOOTH_AUDIO: GUID = GUID::from_u128(0x7fa06c40_b8f6_4c7e_8556_e8c33a12e54d);
const RECONNECT: u32 = 0;
const DISCONNECT: u32 = 1;
const GET: u32 = 1;
const IOCTL_KS_PROPERTY: u32 = 0x002F_0003;

/// Connected ones first.
pub fn devices() -> Vec<Device> {
    let _com = ComGuard::multithreaded();
    let filters = audio_filters();
    let mut devices = classic();
    for device in &mut devices {
        device.audio = filters.iter().any(|path| belongs(&device.address, path));
    }
    let low_energy = low_energy()
        .inspect_err(|error| log::debug!("No list of Bluetooth LE devices: {error}"))
        .unwrap_or_default();
    let mut devices = merge(devices, low_energy);
    for device in devices.iter_mut().filter(|device| device.connected) {
        device.battery = battery(&device.address);
    }
    devices
}

/// A device that speaks both kinds of Bluetooth is listed once.
fn merge(mut devices: Vec<Device>, others: Vec<Device>) -> Vec<Device> {
    for other in others {
        let same =
            |device: &&mut Device| device.address == other.address || device.name == other.name;
        match devices.iter_mut().find(same) {
            Some(device) => device.connected |= other.connected,
            None => devices.push(other),
        }
    }
    devices.retain(|device| !device.name.is_empty());
    devices.sort_by_key(|device| (!device.connected, device.name.to_lowercase()));
    devices
}

/// From what Windows has written down, so the answer comes at once.
fn classic() -> Vec<Device> {
    let wanted = BLUETOOTH_DEVICE_SEARCH_PARAMS {
        dwSize: size_of::<BLUETOOTH_DEVICE_SEARCH_PARAMS>() as u32,
        fReturnAuthenticated: true.into(),
        fReturnRemembered: true.into(),
        fReturnConnected: true.into(),
        ..Default::default()
    };
    let empty = BLUETOOTH_DEVICE_INFO {
        dwSize: size_of::<BLUETOOTH_DEVICE_INFO>() as u32,
        ..Default::default()
    };
    let mut found: Vec<Device> = Vec::new();
    let mut info = empty;
    unsafe {
        // Fails when there is none, and without Bluetooth.
        let Ok(search) = BluetoothFindFirstDevice(&wanted, &mut info) else {
            return found;
        };
        loop {
            let address = address(info.Address.Anonymous.ullLong);
            let paired = info.fRemembered.as_bool() || info.fAuthenticated.as_bool();
            if paired && !found.iter().any(|device| device.address == address) {
                found.push(Device {
                    address,
                    name: text(&info.szName),
                    connected: info.fConnected.as_bool(),
                    audio: false,
                    battery: None,
                });
            }
            info = empty;
            if BluetoothFindNextDevice(search, &mut info).is_err() {
                break;
            }
        }
        let _ = BluetoothFindDeviceClose(search);
    }
    found
}

fn low_energy() -> windows::core::Result<Vec<Device>> {
    let connected = low_energy_ids(&only_paired(
        &BluetoothLEDevice::GetDeviceSelectorFromConnectionStatus(
            BluetoothConnectionStatus::Connected,
        )?,
    ))?;
    let paired = low_energy_ids(&BluetoothLEDevice::GetDeviceSelectorFromPairingState(true)?)?;
    let device = |(id, name): (String, String)| Device {
        connected: connected.iter().any(|(other, _)| *other == id),
        address: address_in(&id),
        name,
        audio: false,
        battery: None,
    };
    Ok(paired.into_iter().map(device).collect())
}

/// With their names.
fn low_energy_ids(wanted: &HSTRING) -> windows::core::Result<Vec<(String, String)>> {
    let found = wait(DeviceInformation::FindAllAsyncAqsFilter(wanted)?)?;
    (0..found.Size()?)
        .map(|index| {
            let info = found.GetAt(index)?;
            Ok((info.Id()?.to_string(), info.Name()?.to_string()))
        })
        .collect()
}

fn only_paired(devices: &HSTRING) -> HSTRING {
    format!("{devices} AND {PAIRED}").into()
}

/// Of the device with this address, if it tells.
fn battery(address: &str) -> Option<u8> {
    let parts = PARTS.into_iter().flat_map(parts);
    parts
        .filter(|id| belongs(address, id))
        .find_map(|id| charge(&id))
}

/// The ids of the parts that are there now.
fn parts(of: PCWSTR) -> Vec<String> {
    let flags = CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT;
    let mut length = 0;
    unsafe {
        if CM_Get_Device_ID_List_SizeW(&mut length, of, flags) != CR_SUCCESS {
            return Vec::new();
        }
        let mut ids = vec![0; length as usize];
        if CM_Get_Device_ID_ListW(of, &mut ids, flags) != CR_SUCCESS {
            return Vec::new();
        }
        split(&ids)
    }
}

/// One after another, each with a zero behind it.
fn split(names: &[u16]) -> Vec<String> {
    names
        .split(|&unit| unit == 0)
        .filter(|name| !name.is_empty())
        .map(String::from_utf16_lossy)
        .collect()
}

fn charge(part: &str) -> Option<u8> {
    let (mut node, mut kind, mut percent, mut size) = (0, DEVPROPTYPE::default(), 0u8, 1);
    let found = unsafe {
        let id = HSTRING::from(part);
        CM_Locate_DevNodeW(&mut node, PCWSTR(id.as_ptr()), CM_LOCATE_DEVNODE_NORMAL) == CR_SUCCESS
            && CM_Get_DevNode_PropertyW(node, &BATTERY, &mut kind, Some(&mut percent), &mut size, 0)
                == CR_SUCCESS
    };
    (found && kind == DEVPROP_TYPE_BYTE && percent <= 100).then_some(percent)
}

/// Written as Windows does in its ids.
fn address(number: u64) -> String {
    let bytes = (0..6).rev().map(|at| (number >> (8 * at)) as u8);
    let bytes: Vec<_> = bytes.map(|byte| format!("{byte:02x}")).collect();
    bytes.join(":")
}

/// From an id such as `BluetoothLE#BluetoothLE<adapter>-<device>`.
fn address_in(id: &str) -> String {
    let (_, address) = id.rsplit_once('-').unwrap_or(("", id));
    address.to_ascii_lowercase()
}

/// Whether the path or id of a part belongs to the device.
fn belongs(address: &str, path: &str) -> bool {
    let address = address.replace(':', "");
    let path = path.to_ascii_lowercase();
    address.len() == 12 && path.contains("bth") && path.contains(&address)
}

/// Where the sound drivers take requests.
fn audio_filters() -> Vec<String> {
    let mut length = 0;
    let all = PCWSTR::null();
    let present = CM_GET_DEVICE_INTERFACE_LIST_PRESENT;
    unsafe {
        let sized = CM_Get_Device_Interface_List_SizeW(&mut length, &AUDIO_FILTERS, all, present);
        let mut names = vec![0; length as usize];
        if sized != CR_SUCCESS
            || CM_Get_Device_Interface_ListW(&AUDIO_FILTERS, all, &mut names, present) != CR_SUCCESS
        {
            return Vec::new();
        }
        split(&names)
    }
}

/// By what Windows has written down; headphones and speakers are always there.
pub fn is_connected(address: &str) -> bool {
    let devices = classic();
    let device = devices.iter().find(|device| device.address == address);
    device.is_some_and(|device| device.connected)
}

/// Asks the sound driver, which answers before the device does.
pub fn connect(address: &str, on: bool) -> Result<()> {
    let request = Property {
        set: BLUETOOTH_AUDIO,
        id: if on { RECONNECT } else { DISCONNECT },
        flags: GET,
    };
    let mut accepted = false;
    for path in audio_filters() {
        if belongs(address, &path) {
            accepted |= send(&path, &request)
                .inspect_err(|error| log::debug!("Not taken by {path}: {error}"))
                .is_ok();
        }
    }
    accepted.then_some(()).ok_or(Error::Control(
        "This device can only be connected from the Windows settings",
    ))
}

fn send(path: &str, request: &Property) -> windows::core::Result<()> {
    unsafe {
        let filter = CreateFileW(
            &HSTRING::from(path),
            (GENERIC_READ | GENERIC_WRITE).0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )?;
        let sent = DeviceIoControl(
            filter,
            IOCTL_KS_PROPERTY,
            Some((&raw const *request).cast()),
            size_of::<Property>() as u32,
            None,
            0,
            Some(&mut 0),
            None,
        );
        let _ = CloseHandle(filter);
        sent
    }
}

/// A paired device that came or went.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub name: String,
    pub connected: bool,
    pub battery: Option<u8>,
}

/// Reports them until it is dropped, on threads that belong to Windows.
pub struct Watch(Vec<DeviceWatcher>);

impl Drop for Watch {
    fn drop(&mut self) {
        for watcher in &self.0 {
            let _ = watcher.Stop();
        }
    }
}

/// The devices that are connected already are not reported.
pub fn watch(on_change: impl Fn(Change) + Send + Sync + 'static) -> Result<Watch> {
    let _com = ComGuard::multithreaded();
    let on_change = Arc::new(on_change);
    let connected = BluetoothConnectionStatus::Connected;
    let mut watch = Watch(Vec::new());
    for devices in [
        BluetoothDevice::GetDeviceSelectorFromConnectionStatus(connected)?,
        BluetoothLEDevice::GetDeviceSelectorFromConnectionStatus(connected)?,
    ] {
        watch.0.push(follow(&devices, on_change.clone())?);
    }
    Ok(watch)
}

fn follow(
    devices: &HSTRING,
    on_change: Arc<impl Fn(Change) + Send + Sync + 'static>,
) -> windows::core::Result<DeviceWatcher> {
    let watcher = DeviceInformation::CreateWatcherAqsFilter(&only_paired(devices))?;
    let listed = Arc::new(AtomicBool::new(false));
    // One that goes away is announced by its id only.
    let names = Arc::<Mutex<HashMap<String, String>>>::default();

    let done = listed.clone();
    watcher.EnumerationCompleted(&TypedEventHandler::new(move |_, _| {
        done.store(true, Ordering::Relaxed);
        Ok(())
    }))?;

    let (known, ready, report) = (names.clone(), listed.clone(), on_change.clone());
    watcher.Added(&TypedEventHandler::new(
        move |_, info: Ref<DeviceInformation>| {
            let info = info.ok()?;
            let name = info.Name()?.to_string();
            if name.is_empty() {
                return Ok(());
            }
            let id = info.Id()?.to_string();
            let battery = battery(&address_in(&id));
            known
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(id, name.clone());
            if ready.load(Ordering::Relaxed) {
                report(Change {
                    name,
                    connected: true,
                    battery,
                });
            }
            Ok(())
        },
    ))?;
    watcher.Removed(&TypedEventHandler::new(
        move |_, gone: Ref<DeviceInformationUpdate>| {
            let id = gone.ok()?.Id()?.to_string();
            let name = names
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(&id);
            if let Some(name) = name.filter(|_| listed.load(Ordering::Relaxed)) {
                on_change(Change {
                    name,
                    connected: false,
                    battery: None,
                });
            }
            Ok(())
        },
    ))?;
    watcher.Start()?;
    Ok(watcher)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILTER: &str = r"\\?\BTHENUM#{0000110b-0000-1000-8000-00805f9b34fb}_LOCALMFG&0002#7&2a1b&0&A1B2C3D4E5F6_C00000000#{6994ad04-93ef-11d0-a3cc-00a0c9223196}\whsbtsnk";

    fn device(address: &str, name: &str, connected: bool) -> Device {
        Device {
            address: address.into(),
            name: name.into(),
            connected,
            audio: false,
            battery: None,
        }
    }

    #[test]
    fn parts_are_matched_to_their_device() {
        let ours = address(0xA1B2_C3D4_E5F6);
        assert_eq!(ours, "a1:b2:c3:d4:e5:f6");
        assert!(belongs(&ours, FILTER));
        assert!(!belongs(&address(0x0011_2233_4455), FILTER));
        assert!(!belongs(&ours, &FILTER.replace("BTHENUM", "USB")));
        assert!(!belongs("", FILTER));
        assert_eq!(
            address_in("BluetoothLE#BluetoothLE00:11:22:33:44:55-A1:b2:c3:d4:e5:f6"),
            ours
        );
    }

    #[test]
    fn a_device_with_both_kinds_of_bluetooth_is_listed_once() {
        let list = merge(
            vec![device("1", "Speaker", false), device("2", "Buds", false)],
            vec![
                device("9", "Buds", true),
                device("3", "Mouse", true),
                device("1", "LE-Speaker", false),
                device("4", "", true),
            ],
        );
        let names: Vec<_> = list.iter().map(|device| device.name.as_str()).collect();
        assert_eq!(names, ["Buds", "Mouse", "Speaker"]);
        assert!(list[0].connected && !list[2].connected);
    }

    /// Without names, which are the user's.
    #[test]
    #[ignore = "reads the paired devices"]
    fn reads_this_computer() {
        for _ in 0..2 {
            let started = std::time::Instant::now();
            let classic = classic().len();
            let first = started.elapsed();
            let list = devices();
            println!(
                "{} parts, {classic} classic in {first:?}; {} in all, {} connected, {} for sound, {} tell their charge, in {:?}",
                PARTS.into_iter().flat_map(parts).count(),
                list.len(),
                list.iter().filter(|device| device.connected).count(),
                list.iter().filter(|device| device.audio).count(),
                list.iter().filter(|device| device.battery.is_some()).count(),
                started.elapsed()
            );
        }
        assert!(devices().iter().all(|device| device.address.len() == 17));
        let watch = watch(|_| ()).unwrap();
        std::thread::sleep(std::time::Duration::from_secs(1));
        assert_eq!(watch.0.len(), 2);
    }
}
