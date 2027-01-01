//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! Windows' Do not disturb.

use windows::{
    core::{w, PCWSTR},
    Win32::System::Com::{CoCreateInstance, CLSCTX_LOCAL_SERVER},
};

use super::{com::ComGuard, registry, wnf};
use crate::utils::Result;

/// Which notifications get through: 0 all, 1 important ones, 2 alarms.
const ACTIVE_PROFILE: u64 = 0x0D83_063E_A3BF_1C75;

/// Where Windows keeps the choice, below a key that is named after the account.
const STORE: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\CloudStore\\Store\\DefaultAccount\\Current";
const SETTINGS: &str = "windows.data.donotdisturb.quiethourssettings";

const QUIET: [&str; 2] = [
    "Microsoft.QuietHoursProfile.PriorityOnly",
    "Microsoft.QuietHoursProfile.AlarmsOnly",
];
const OPEN: &str = "Microsoft.QuietHoursProfile.Unrestricted";

/// `None` when this version of Windows does not tell.
pub fn is_on() -> Option<bool> {
    wnf::number(ACTIVE_PROFILE)
        .map(|profile| profile != 0)
        .or_else(stored)
}

fn stored() -> Option<bool> {
    let ending = format!("${SETTINGS}");
    let account = registry::subkeys(STORE)
        .into_iter()
        .find(|key| key.to_ascii_lowercase().ends_with(&ending))?;
    let data = registry::binary(&format!("{STORE}\\{account}\\{SETTINGS}"), "Data")?;
    chosen(&data)
}

/// The name of the profile is somewhere in the value, as UTF-16.
fn chosen(data: &[u8]) -> Option<bool> {
    let has = |name: &str| {
        let name: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
        data.windows(name.len()).any(|part| {
            part.iter()
                .zip(&name)
                .all(|(a, b)| a.eq_ignore_ascii_case(b))
        })
    };
    if QUIET.into_iter().any(has) {
        Some(true)
    } else {
        has(OPEN).then_some(false)
    }
}

/// Through the service behind Windows' own switch.
pub fn set(on: bool) -> Result<()> {
    let _com = ComGuard::multithreaded();
    let profile: PCWSTR = if on {
        w!("Microsoft.QuietHoursProfile.PriorityOnly")
    } else {
        w!("Microsoft.QuietHoursProfile.Unrestricted")
    };
    unsafe {
        let settings: service::IQuietHoursSettings =
            CoCreateInstance(&service::QUIET_HOURS_SETTINGS, None, CLSCTX_LOCAL_SERVER)?;
        Ok(settings.put_UserSelectedProfile(profile).ok()?)
    }
}

#[allow(non_snake_case)] // As Windows calls them.
mod service {
    use windows::core::{interface, IUnknown, IUnknown_Vtbl, GUID, HRESULT, PCWSTR, PWSTR};

    pub const QUIET_HOURS_SETTINGS: GUID = GUID::from_u128(0xf53321fa_34f8_4b7f_b9a3_361877cb94cf);

    /// The first one only holds its place.
    #[interface("6bff4732-81ec-4ffb-ae67-b6c1bc29631f")]
    pub unsafe trait IQuietHoursSettings: IUnknown {
        fn get_UserSelectedProfile(&self, profile: *mut PWSTR) -> HRESULT;
        pub fn put_UserSelectedProfile(&self, profile: PCWSTR) -> HRESULT;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(before: usize, name: &str) -> Vec<u8> {
        let mut data = vec![0x43; before];
        data.extend(name.encode_utf16().flat_map(u16::to_le_bytes));
        data.extend([0xca, 0x28, 0, 0]);
        data
    }

    #[test]
    fn finds_the_profile_wherever_it_is() {
        for before in [0, 23, 24] {
            assert_eq!(chosen(&value(before, QUIET[0])), Some(true));
            assert_eq!(chosen(&value(before, QUIET[1])), Some(true));
            assert_eq!(chosen(&value(before, OPEN)), Some(false));
        }
        assert_eq!(chosen(&value(3, "Something else")), None);
        assert_eq!(chosen(&[]), None);
    }

    #[test]
    #[ignore = "reads whether Do not disturb is on"]
    fn reads_this_computer() {
        let live = wnf::number(ACTIVE_PROFILE);
        println!("do not disturb: {live:?}, stored: {:?}", stored());
        assert!(is_on().is_some());
        // The service that switches it exists on this version of Windows.
        let _com = ComGuard::multithreaded();
        let _: service::IQuietHoursSettings =
            unsafe { CoCreateInstance(&service::QUIET_HOURS_SETTINGS, None, CLSCTX_LOCAL_SERVER) }
                .unwrap();
    }
}
