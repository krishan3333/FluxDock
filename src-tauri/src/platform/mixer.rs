//! The volume of each application, and where the sound goes.

use std::ffi::c_void;

use windows::{
    core::{interface, IUnknown, IUnknown_Vtbl, Interface, GUID, HRESULT, HSTRING, PCWSTR},
    Win32::{
        Devices::FunctionDiscovery::PKEY_Device_FriendlyName,
        Foundation::S_OK,
        Media::Audio::{
            eCommunications, eConsole, eMultimedia, eRender, AudioSessionStateActive,
            AudioSessionStateExpired, ERole, IAudioSessionControl2, IAudioSessionManager2,
            IMMDevice, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator,
            DEVICE_STATE_ACTIVE,
        },
        System::Com::{
            CoCreateInstance, StructuredStorage::PropVariantToStringAlloc, CLSCTX_ALL, STGM_READ,
        },
    },
};

use super::{
    com::{take_string, ComGuard},
    identity::{process_details, Resolver},
};
use crate::{
    applications::AppIdentity,
    system::{MixerApp, MixerView, Output},
    utils::{Error, Result},
};

/// Beeps and notifications, which belong to no program.
const SYSTEM_SOUNDS: &str = "system";

const POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

use policy::IPolicyConfig;

#[allow(non_snake_case)] // As Windows calls them.
mod policy {
    use super::*;

    /// Windows has no documented way to choose the output. This is what its own
    /// settings use, unchanged since Windows 7. Only the last method is called; the
    /// others hold its place.
    #[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
    pub unsafe trait IPolicyConfig: IUnknown {
        fn GetMixFormat(&self, device: PCWSTR, format: *mut *mut c_void) -> HRESULT;
        fn GetDeviceFormat(
            &self,
            device: PCWSTR,
            default: i32,
            format: *mut *mut c_void,
        ) -> HRESULT;
        fn ResetDeviceFormat(&self, device: PCWSTR) -> HRESULT;
        fn SetDeviceFormat(&self, device: PCWSTR, a: *mut c_void, b: *mut c_void) -> HRESULT;
        fn GetProcessingPeriod(&self, device: PCWSTR, d: i32, a: *mut i64, b: *mut i64) -> HRESULT;
        fn SetProcessingPeriod(&self, device: PCWSTR, period: *mut i64) -> HRESULT;
        fn GetShareMode(&self, device: PCWSTR, mode: *mut c_void) -> HRESULT;
        fn SetShareMode(&self, device: PCWSTR, mode: *mut c_void) -> HRESULT;
        fn GetPropertyValue(&self, d: PCWSTR, s: i32, k: *const c_void, v: *mut c_void) -> HRESULT;
        fn SetPropertyValue(&self, d: PCWSTR, s: i32, k: *const c_void, v: *mut c_void) -> HRESULT;
        pub fn SetDefaultEndpoint(&self, device: PCWSTR, role: ERole) -> HRESULT;
    }
}

/// Remembers names, because asking the shell for them is slow.
#[derive(Default)]
pub struct Mixer {
    resolver: Resolver,
    /// As they were last listed, for their icons.
    known: Vec<AppIdentity>,
}

struct Session {
    /// `None` for the system sounds.
    app: Option<AppIdentity>,
    volume: ISimpleAudioVolume,
    active: bool,
}

impl Session {
    fn id(&self) -> &str {
        self.app.as_ref().map_or(SYSTEM_SOUNDS, |app| &app.id)
    }
}

fn enumerator() -> Result<IMMDeviceEnumerator> {
    Ok(unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? })
}

fn device_id(device: &IMMDevice) -> Option<String> {
    unsafe { device.GetId() }.ok().and_then(take_string)
}

fn device_name(device: &IMMDevice) -> Option<String> {
    unsafe {
        let store = device.OpenPropertyStore(STGM_READ).ok()?;
        let value = store.GetValue(&PKEY_Device_FriendlyName).ok()?;
        PropVariantToStringAlloc(&value).ok().and_then(take_string)
    }
}

fn outputs(enumerator: &IMMDeviceEnumerator) -> Result<Vec<Output>> {
    unsafe {
        let current = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok();
        let current = current.as_ref().and_then(device_id);
        let devices = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        let mut outputs: Vec<_> = (0..devices.GetCount()?)
            .filter_map(|index| {
                let device = devices.Item(index).ok()?;
                let id = device_id(&device)?;
                Some(Output {
                    name: device_name(&device)?,
                    current: current.as_ref() == Some(&id),
                    id,
                })
            })
            .collect();
        outputs.sort_by_cached_key(|output| output.name.to_lowercase());
        Ok(outputs)
    }
}

impl Mixer {
    /// Everything that can be heard on the current output. Not for the main thread.
    fn sessions(&mut self, enumerator: &IMMDeviceEnumerator) -> Result<Vec<Session>> {
        let mut found = Vec::new();
        unsafe {
            let Ok(device) = enumerator.GetDefaultAudioEndpoint(eRender, eConsole) else {
                return Ok(found); // No sound device.
            };
            let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
            let sessions = manager.GetSessionEnumerator()?;
            for index in 0..sessions.GetCount()? {
                let control: IAudioSessionControl2 = sessions.GetSession(index)?.cast()?;
                let state = control.GetState()?;
                if state == AudioSessionStateExpired {
                    continue;
                }
                let app = if control.IsSystemSoundsSession() == S_OK {
                    None
                } else {
                    let (path, id) = process_details(control.GetProcessId()?);
                    let Some(app) = self.resolver.resolve(id, path) else {
                        continue; // The program is gone, or out of reach.
                    };
                    Some(app)
                };
                found.push(Session {
                    app,
                    volume: control.cast()?,
                    active: state == AudioSessionStateActive,
                });
            }
        }
        Ok(found)
    }

    pub fn view(&mut self) -> Result<MixerView> {
        let _com = ComGuard::new();
        let enumerator = enumerator()?;
        let mut apps: Vec<MixerApp> = Vec::new();
        let sessions = self.sessions(&enumerator)?;
        for session in &sessions {
            let (level, muted) = unsafe {
                (
                    (session.volume.GetMasterVolume()? * 100.0).round() as u8,
                    session.volume.GetMute()?.as_bool(),
                )
            };
            // A browser has a session for each of its processes.
            if let Some(app) = apps.iter_mut().find(|app| app.id == session.id()) {
                app.level = app.level.max(level);
                app.muted &= muted;
                app.active |= session.active;
                continue;
            }
            apps.push(MixerApp {
                id: session.id().to_owned(),
                name: session
                    .app
                    .as_ref()
                    .map_or("System sounds", |app| &app.name)
                    .to_owned(),
                level,
                muted,
                active: session.active,
            });
        }
        // The order does not depend on who is playing, or sliders would jump.
        apps.sort_by_cached_key(|app| (app.id == SYSTEM_SOUNDS, app.name.to_lowercase()));
        self.known = sessions
            .into_iter()
            .filter_map(|session| session.app)
            .collect();
        Ok(MixerView {
            outputs: outputs(&enumerator)?,
            apps,
        })
    }

    pub fn app(&self, id: &str) -> Result<AppIdentity> {
        let app = self.known.iter().find(|app| app.id == id);
        app.cloned().ok_or(Error::UnknownApp)
    }

    fn change(
        &mut self,
        id: &str,
        action: impl Fn(&ISimpleAudioVolume) -> windows::core::Result<()>,
    ) -> Result<()> {
        let _com = ComGuard::new();
        let sessions = self.sessions(&enumerator()?)?;
        let mut mine = sessions
            .iter()
            .filter(|session| session.id() == id)
            .peekable();
        if mine.peek().is_none() {
            return Err(Error::UnknownApp);
        }
        Ok(mine.try_for_each(|session| action(&session.volume))?)
    }

    /// Turning it up also unmutes, as for the volume of the computer.
    pub fn set_level(&mut self, id: &str, percent: u8) -> Result<()> {
        let level = f32::from(percent.min(100)) / 100.0;
        self.change(id, |volume| unsafe {
            volume.SetMasterVolume(level, std::ptr::null())?;
            if percent > 0 && volume.GetMute()?.as_bool() {
                volume.SetMute(false, std::ptr::null())?;
            }
            Ok(())
        })
    }

    pub fn set_muted(&mut self, id: &str, muted: bool) -> Result<()> {
        self.change(id, |volume| unsafe {
            volume.SetMute(muted, std::ptr::null())
        })
    }
}

/// Sends the sound of all programs somewhere else.
pub fn set_output(id: &str) -> Result<()> {
    let _com = ComGuard::new();
    // Only a device from the list; Windows does not check it.
    if !outputs(&enumerator()?)?
        .iter()
        .any(|output| output.id == id)
    {
        return Err(Error::UnknownDevice);
    }
    let id = HSTRING::from(id);
    unsafe {
        let policy: IPolicyConfig = CoCreateInstance(&POLICY_CONFIG, None, CLSCTX_ALL)?;
        // The last one is for calls.
        for role in [eConsole, eMultimedia, eCommunications] {
            policy.SetDefaultEndpoint(PCWSTR(id.as_ptr()), role).ok()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "Windows integration: reads the audio devices and programs with sound"]
    fn lists_this_computer() {
        let view = Mixer::default().view().unwrap();
        for output in &view.outputs {
            println!("{} {}", output.current, output.name);
        }
        for app in &view.apps {
            println!("{} {}% muted {}", app.name, app.level, app.muted);
        }
        assert!(view.outputs.iter().filter(|output| output.current).count() <= 1);
        // The interface for choosing an output exists on this version of Windows.
        let _com = ComGuard::new();
        let _: IPolicyConfig =
            unsafe { CoCreateInstance(&POLICY_CONFIG, None, CLSCTX_ALL) }.unwrap();
        assert!(matches!(set_output("nothing"), Err(Error::UnknownDevice)));
        assert!(Mixer::default().set_level("nothing", 50).is_err());
    }
}
