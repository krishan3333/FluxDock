//! The time, and what a time on the user's own clock means.

use std::time::{SystemTime, UNIX_EPOCH};

use windows::Win32::{
    Foundation::{FILETIME, SYSTEMTIME},
    System::SystemInformation::GetLocalTime,
    System::Time::{
        SystemTimeToFileTime, TzSpecificLocalTimeToSystemTimeEx, DYNAMIC_TIME_ZONE_INFORMATION,
    },
};

use crate::todos::LocalTime;

/// Windows counts from 1601, in steps of 100 nanoseconds.
const MILLISECONDS_1601_TO_1970: u64 = 11_644_473_600_000;

/// Milliseconds since 1970.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_millis() as u64)
}

/// What the user's own clock shows.
pub fn local() -> LocalTime {
    let now = unsafe { GetLocalTime() };
    LocalTime {
        year: now.wYear,
        month: now.wMonth,
        day: now.wDay,
        hour: now.wHour,
        minute: now.wMinute,
    }
}

/// Milliseconds since 1970, by the time zone the computer is in now. `None`
/// for dates that do not exist.
pub fn from_local(time: LocalTime) -> Option<u64> {
    in_zone(None, time)
}

fn in_zone(zone: Option<&DYNAMIC_TIME_ZONE_INFORMATION>, time: LocalTime) -> Option<u64> {
    let local = SYSTEMTIME {
        wYear: time.year,
        wMonth: time.month,
        wDay: time.day,
        wHour: time.hour,
        wMinute: time.minute,
        ..Default::default()
    };
    let mut universal = SYSTEMTIME::default();
    let mut file = FILETIME::default();
    unsafe {
        // Refuses impossible dates, which the conversion below may not.
        SystemTimeToFileTime(&local, &mut file).ok()?;
        let zone = zone.map(std::ptr::from_ref);
        TzSpecificLocalTimeToSystemTimeEx(zone, &local, &mut universal).ok()?;
        SystemTimeToFileTime(&universal, &mut file).ok()?;
    }
    let steps = u64::from(file.dwHighDateTime) << 32 | u64::from(file.dwLowDateTime);
    (steps / 10_000).checked_sub(MILLISECONDS_1601_TO_1970)
}

#[cfg(test)]
mod tests {
    use windows::Win32::System::Time::EnumDynamicTimeZoneInformation;

    use super::*;

    const HOUR: u64 = 3_600_000;

    fn zone(name: &str) -> DYNAMIC_TIME_ZONE_INFORMATION {
        for index in 0.. {
            let mut zone = DYNAMIC_TIME_ZONE_INFORMATION::default();
            if unsafe { EnumDynamicTimeZoneInformation(index, &mut zone) } != 0 {
                break;
            }
            let end = zone.TimeZoneKeyName.iter().position(|unit| *unit == 0);
            if String::from_utf16_lossy(&zone.TimeZoneKeyName[..end.unwrap()]) == name {
                return zone;
            }
        }
        panic!("Windows does not know {name}");
    }

    fn time(year: u16, month: u16, day: u16, hour: u16, minute: u16) -> LocalTime {
        LocalTime {
            year,
            month,
            day,
            hour,
            minute,
        }
    }

    #[test]
    fn follows_the_time_zone_and_its_daylight_saving() {
        // 1 January 2027, midnight in Greenwich.
        let new_year = 1_798_761_600_000;
        let utc = zone("UTC");
        assert_eq!(in_zone(Some(&utc), time(2027, 1, 1, 0, 0)), Some(new_year));
        let india = zone("India Standard Time");
        assert_eq!(
            in_zone(Some(&india), time(2027, 1, 1, 5, 30)),
            Some(new_year)
        );
        let new_york = zone("Eastern Standard Time");
        let at = |local| in_zone(Some(&new_york), local).unwrap();
        assert_eq!(at(time(2026, 12, 31, 19, 0)), new_year);
        // The clocks go forward on 14 March and back on 7 November 2027.
        let day = |before, after| at(after) - at(before);
        assert_eq!(
            day(time(2027, 3, 13, 9, 0), time(2027, 3, 14, 9, 0)),
            23 * HOUR
        );
        assert_eq!(
            day(time(2027, 11, 6, 9, 0), time(2027, 11, 7, 9, 0)),
            25 * HOUR
        );
        // An hour that is skipped, and one that comes twice, still mean something.
        let skipped = at(time(2027, 3, 14, 2, 30));
        assert!(at(time(2027, 3, 14, 1, 0)) < skipped && skipped <= at(time(2027, 3, 14, 4, 0)));
        let twice = at(time(2027, 11, 7, 1, 30));
        assert_eq!(twice - at(time(2027, 11, 7, 0, 30)), HOUR);
    }

    #[test]
    fn refuses_dates_that_do_not_exist() {
        for wrong in [
            time(2027, 2, 29, 9, 0),
            time(2027, 4, 31, 9, 0),
            time(2027, 13, 1, 9, 0),
            time(2027, 0, 1, 9, 0),
            time(2027, 1, 1, 24, 0),
            time(2027, 1, 1, 9, 60),
        ] {
            assert_eq!(from_local(wrong), None, "{wrong:?}");
        }
        assert!(from_local(time(2028, 2, 29, 9, 0)).is_some());
    }
}
