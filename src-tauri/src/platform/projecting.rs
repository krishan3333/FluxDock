//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! How several screens are used together, as with Windows+P.

use std::collections::HashSet;

use windows::Win32::{
    Devices::Display::{
        GetDisplayConfigBufferSizes, QueryDisplayConfig, SetDisplayConfig, DISPLAYCONFIG_MODE_INFO,
        DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_TOPOLOGY_ID, QDC_ALL_PATHS, QDC_DATABASE_CURRENT,
        QUERY_DISPLAY_CONFIG_FLAGS, SDC_APPLY, SDC_TOPOLOGY_CLONE, SDC_TOPOLOGY_EXTEND,
        SDC_TOPOLOGY_EXTERNAL, SDC_TOPOLOGY_INTERNAL, SET_DISPLAY_CONFIG_FLAGS,
    },
    Foundation::ERROR_SUCCESS,
};

use crate::{
    controls::Projection,
    utils::{Error, Result},
};

fn flag(projection: Projection) -> SET_DISPLAY_CONFIG_FLAGS {
    match projection {
        Projection::First => SDC_TOPOLOGY_INTERNAL,
        Projection::Duplicate => SDC_TOPOLOGY_CLONE,
        Projection::Extend => SDC_TOPOLOGY_EXTEND,
        Projection::Second => SDC_TOPOLOGY_EXTERNAL,
    }
}

/// Windows uses the same numbers for reading it as for changing it.
fn projection(topology: u32) -> Option<Projection> {
    Projection::ALL
        .into_iter()
        .find(|&projection| flag(projection).0 == topology)
}

pub(super) fn paths(
    flags: QUERY_DISPLAY_CONFIG_FLAGS,
    topology: Option<&mut DISPLAYCONFIG_TOPOLOGY_ID>,
) -> Result<Vec<DISPLAYCONFIG_PATH_INFO>> {
    let (mut path_count, mut mode_count) = (0, 0);
    unsafe {
        GetDisplayConfigBufferSizes(flags, &mut path_count, &mut mode_count).ok()?;
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_count as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count as usize];
        QueryDisplayConfig(
            flags,
            &mut path_count,
            paths.as_mut_ptr(),
            &mut mode_count,
            modes.as_mut_ptr(),
            topology.map(std::ptr::from_mut),
        )
        .ok()?;
        paths.truncate(path_count as usize);
        Ok(paths)
    }
}

pub fn current() -> Option<Projection> {
    let mut topology = DISPLAYCONFIG_TOPOLOGY_ID::default();
    paths(QDC_DATABASE_CURRENT, Some(&mut topology)).ok()?;
    projection(topology.0 as u32)
}

/// How many screens are connected, also those that show nothing now.
pub fn screens() -> usize {
    let connected: HashSet<_> = paths(QDC_ALL_PATHS, None)
        .unwrap_or_default()
        .iter()
        .map(|path| path.targetInfo)
        .filter(|target| target.targetAvailable.as_bool())
        .map(|target| {
            let adapter = target.adapterId;
            (adapter.HighPart, adapter.LowPart, target.id)
        })
        .collect();
    connected.len()
}

pub fn set(projection: Projection) -> Result<()> {
    let status = unsafe { SetDisplayConfig(None, None, flag(projection) | SDC_APPLY) };
    if status == ERROR_SUCCESS.0 as i32 {
        Ok(())
    } else {
        log::warn!("Could not change how screens are used: {status}");
        Err(Error::Control(
            "Windows could not use the screens like that",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_back_what_it_sets() {
        for each in Projection::ALL {
            assert_eq!(projection(flag(each).0), Some(each));
        }
        assert_eq!(projection(0), None);
    }

    #[test]
    #[ignore = "reads how the screens are used"]
    fn reads_this_computer() {
        println!("{:?} with {} screens", current(), screens());
        assert!(screens() >= 1);
    }
}
