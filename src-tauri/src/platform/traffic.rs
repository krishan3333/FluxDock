//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! How much has gone through the network so far.

use std::slice;

use windows::Win32::NetworkManagement::{
    IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2},
    Ndis::IfOperStatusUp,
};

const HARDWARE: u8 = 1;
const FILTER: u8 = 2;

/// Bytes received and sent by everything that is plugged in. What a VPN carries
/// goes through one of those too, so it is not counted twice.
pub fn totals() -> Option<(u64, u64)> {
    let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    unsafe {
        if GetIfTable2(&mut table).is_err() || table.is_null() {
            return None;
        }
        let count = (*table).NumEntries as usize;
        let first = (&raw const (*table).Table).cast();
        let rows: &[windows::Win32::NetworkManagement::IpHelper::MIB_IF_ROW2] =
            slice::from_raw_parts(first, count);
        let total = rows
            .iter()
            .filter(|row| {
                let flags = row.InterfaceAndOperStatusFlags._bitfield;
                let plain = flags & HARDWARE != 0 && flags & FILTER == 0;
                plain && row.OperStatus == IfOperStatusUp
            })
            .fold((0u64, 0u64), |(down, up), row| {
                (
                    down.saturating_add(row.InOctets),
                    up.saturating_add(row.OutOctets),
                )
            });
        FreeMibTable(table.cast());
        Some(total)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_ever_grows() {
        let before = super::totals().unwrap();
        let after = super::totals().unwrap();
        assert!(after.0 >= before.0 && after.1 >= before.1);
    }
}
