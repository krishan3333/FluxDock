//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! Time zones by name, from the ICU that comes with Windows, so that there is no
//! table of them to keep up to date. Times are in seconds since 1970.

use std::{ffi::c_void, rc::Rc};

use windows::{
    core::{s, PCSTR},
    Win32::{
        Foundation::{FILETIME, SYSTEMTIME},
        Globalization::{
            ucal_close, ucal_get, ucal_getCanonicalTimeZoneID, ucal_getTimeZoneIDForWindowsID,
            ucal_open, ucal_setMillis, UCAL_DST_OFFSET, UCAL_GREGORIAN, UCAL_ZONE_OFFSET,
            U_ZERO_ERROR,
        },
        System::Time::{
            FileTimeToSystemTime, SystemTimeToFileTime, SystemTimeToTzSpecificLocalTimeEx,
        },
    },
};

const LONGEST_NAME: usize = 64;
const DAY: i64 = 24 * 3600;
const HOUR: i64 = 3600;
/// Windows counts from 1601, in steps of 100 nanoseconds.
const SECONDS_1601_TO_1970: i64 = 11_644_473_600;
const STEPS: i64 = 10_000_000;

/// An ICU calendar, which knows one zone.
struct Calendar(*mut *mut c_void);

impl Drop for Calendar {
    fn drop(&mut self) {
        unsafe { ucal_close(self.0) }
    }
}

/// A zone Windows knows.
#[derive(Clone)]
pub struct Zone(Rc<Calendar>);

impl Zone {
    /// By its name in the time zone database, such as `Europe/Berlin`, or the
    /// one Windows uses, such as `India Standard Time`.
    pub fn named(name: &str) -> Option<Self> {
        Self::iana(name).or_else(|| Self::iana(&iana_name(name)?))
    }

    fn iana(name: &str) -> Option<Self> {
        let name: Vec<u16> = name.encode_utf16().collect();
        if name.is_empty() || name.len() > LONGEST_NAME {
            return None;
        }
        let length = name.len() as i32;
        let mut canonical = [0u16; LONGEST_NAME];
        let (mut known, mut status) = (0i8, U_ZERO_ERROR);
        unsafe {
            ucal_getCanonicalTimeZoneID(
                name.as_ptr(),
                length,
                canonical.as_mut_ptr(),
                canonical.len() as i32,
                &mut known,
                &mut status,
            );
            if status.0 > 0 || known == 0 {
                return None;
            }
            let calendar = ucal_open(name.as_ptr(), length, s!("en"), UCAL_GREGORIAN, &mut status);
            (status.0 <= 0 && !calendar.is_null()).then(|| Self(Rc::new(Calendar(calendar))))
        }
    }

    /// How far its clocks are ahead of UTC at a time in UTC.
    fn ahead(&self, utc: i64) -> Option<i64> {
        let calendar = self.0 .0;
        let mut status = U_ZERO_ERROR;
        let milliseconds = unsafe {
            ucal_setMillis(calendar, utc as f64 * 1000.0, &mut status);
            let calendar = calendar.cast_const().cast();
            ucal_get(calendar, UCAL_ZONE_OFFSET, &mut status)
                + ucal_get(calendar, UCAL_DST_OFFSET, &mut status)
        };
        (status.0 <= 0).then(|| i64::from(milliseconds).div_euclid(1000))
    }

    /// What its clocks show at a time in UTC.
    pub fn clock(&self, utc: i64) -> Option<i64> {
        Some(utc + self.ahead(utc)?)
    }

    /// When its clocks show this: the first time of two, and an hour later for
    /// a time they skip.
    pub fn utc(&self, clock: i64) -> Option<i64> {
        let when = |clock: i64| {
            let around = [self.ahead(clock - DAY)?, self.ahead(clock + DAY)?];
            around
                .into_iter()
                .map(|ahead| clock - ahead)
                .filter(|utc| self.clock(*utc) == Some(clock))
                .min()
        };
        when(clock).or_else(|| when(clock + HOUR))
    }
}

fn iana_name(windows: &str) -> Option<String> {
    let name: Vec<u16> = windows.encode_utf16().collect();
    let (mut iana, mut status) = ([0u16; LONGEST_NAME], U_ZERO_ERROR);
    let length = unsafe {
        ucal_getTimeZoneIDForWindowsID(
            name.as_ptr(),
            name.len() as i32,
            PCSTR::null(),
            iana.as_mut_ptr(),
            iana.len() as i32,
            &mut status,
        )
    };
    let name = iana.get(..usize::try_from(length).ok()?)?;
    (status.0 <= 0 && length > 0).then(|| String::from_utf16_lossy(name))
}

/// What the clock of this computer shows at a time in UTC.
pub fn local(utc: i64) -> Option<i64> {
    let steps = u64::try_from((utc + SECONDS_1601_TO_1970).checked_mul(STEPS)?).ok()?;
    let file = FILETIME {
        dwLowDateTime: steps as u32,
        dwHighDateTime: (steps >> 32) as u32,
    };
    let (mut universal, mut local) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    let mut shown = FILETIME::default();
    unsafe {
        FileTimeToSystemTime(&file, &mut universal).ok()?;
        SystemTimeToTzSpecificLocalTimeEx(None, &universal, &mut local).ok()?;
        SystemTimeToFileTime(&local, &mut shown).ok()?;
    }
    let steps = i64::from(shown.dwHighDateTime) << 32 | i64::from(shown.dwLowDateTime);
    Some(steps / STEPS - SECONDS_1601_TO_1970)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::clock;
    use crate::todos::LocalTime;

    /// 1 January 2027, midnight in Greenwich.
    const NEW_YEAR: i64 = 1_798_761_600;

    #[test]
    fn unknown_zones_are_no_zones() {
        let long = "a".repeat(500);
        for name in [
            "",
            "Nowhere",
            "York",
            "Standard Time",
            "Europe/Nowhere",
            &long,
        ] {
            assert!(Zone::named(name).is_none(), "{name}");
        }
    }

    #[test]
    fn both_kinds_of_names_mean_the_same_clocks() {
        for (iana, windows, ahead) in [
            ("Asia/Kolkata", "India Standard Time", 19_800),
            ("America/New_York", "Eastern Standard Time", -5 * HOUR),
            ("Europe/Berlin", "W. Europe Standard Time", HOUR),
        ] {
            let clock = |name| Zone::named(name).unwrap().clock(NEW_YEAR);
            assert_eq!(clock(iana), Some(NEW_YEAR + ahead), "{iana}");
            assert_eq!(clock(windows), clock(iana), "{windows}");
        }
    }

    #[test]
    fn clocks_lead_back_to_the_same_moment_all_year() {
        for name in ["America/New_York", "Australia/Sydney", "Europe/London"] {
            let zone = Zone::named(name).unwrap();
            for hour in 0..366 * 24 {
                let utc = NEW_YEAR + hour * HOUR;
                let clock = zone.clock(utc).unwrap();
                let back = zone.utc(clock).unwrap();
                // An hour that comes twice means the first one.
                let twice = zone.clock(utc - HOUR) == Some(clock);
                assert_eq!(back, if twice { utc - HOUR } else { utc }, "{name}");
            }
        }
    }

    #[test]
    fn a_skipped_time_is_an_hour_later() {
        // New York skipped 2:30 on 14 March 2027.
        let zone = Zone::named("America/New_York").unwrap();
        let day = NEW_YEAR + 72 * DAY;
        let utc = zone.utc(day + 2 * HOUR + 1800).unwrap();
        assert_eq!(zone.clock(utc), Some(day + 3 * HOUR + 1800));
    }

    #[test]
    fn local_time_agrees_with_the_clock() {
        for month in 1..=12 {
            let time = LocalTime {
                year: 2027,
                month,
                day: 15,
                hour: 12,
                minute: 30,
            };
            let utc = (clock::from_local(time).unwrap() / 1000) as i64;
            let shown = local(utc).unwrap();
            assert_eq!(shown.rem_euclid(DAY), 12 * HOUR + 1800);
        }
    }
}
