//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//! How busy the parts of the computer are, from Windows' own counters. Every
//! reading is optional: not every computer has every part.

use std::{collections::HashMap, ffi::c_void, mem::size_of};

use windows::{
    core::{w, GUID, PCWSTR},
    Win32::{
        Foundation::{ERROR_SUCCESS, LUID},
        Graphics::{
            DXCore::{
                DXCoreCreateAdapterFactory, IDXCoreAdapter, IDXCoreAdapterFactory,
                IDXCoreAdapterList, InstanceLuid,
            },
            Dxgi::{CreateDXGIFactory1, IDXGIFactory1},
        },
        NetworkManagement::{
            IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2},
            Ndis::IfOperStatusUp,
        },
        System::Performance::{
            PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData,
            PdhGetFormattedCounterArrayW, PdhGetFormattedCounterValue, PdhOpenQueryW,
            PDH_FMT_COUNTERVALUE, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER,
            PDH_HQUERY, PDH_MORE_DATA,
        },
    },
};

/// What each part of a graphics or AI processor does, as Windows names it.
type Engines = Vec<(String, f64)>;

/// Measures between two moments; the first reading after `open` is the start.
pub struct Counters {
    query: PDH_HQUERY,
    engines: Option<PDH_HCOUNTER>,
    disk: Option<PDH_HCOUNTER>,
    /// The adapters that are AI processors rather than graphics ones.
    neural: Vec<u32>,
    nvidia: Option<LUID>,
}

// SAFETY: a query may be used from any thread, one at a time.
unsafe impl Send for Counters {}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Load {
    /// Percent of the busiest engine, as in Task Manager.
    pub graphics: Option<f32>,
    /// Degrees Celsius.
    pub graphics_heat: Option<u32>,
    pub neural: Option<f32>,
    /// Bytes each second, read and written.
    pub disk: Option<u64>,
}

impl Counters {
    pub fn open() -> Option<Self> {
        let mut query = PDH_HQUERY::default();
        if unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut query) } != 0 {
            return None;
        }
        let add = |path| {
            let mut counter = PDH_HCOUNTER::default();
            let status = unsafe { PdhAddEnglishCounterW(query, path, 0, &mut counter) };
            (status == 0).then_some(counter)
        };
        let counters = Self {
            query,
            engines: add(w!("\\GPU Engine(*)\\Utilization Percentage")),
            disk: add(w!("\\PhysicalDisk(_Total)\\Disk Bytes/sec")),
            neural: neural_adapters(),
            nvidia: nvidia(),
        };
        unsafe { PdhCollectQueryData(query) };
        Some(counters)
    }

    pub fn read(&self) -> Load {
        unsafe { PdhCollectQueryData(self.query) };
        let engines = self.engines();
        let neural = |adapter: Option<u32>| adapter.is_some_and(|a| self.neural.contains(&a));
        // Asking a sleeping graphics processor would wake it and use the battery.
        let awake = self.nvidia.filter(|id| is_busy(&engines, id.LowPart));
        Load {
            graphics: busiest(&engines, |adapter| !neural(adapter)),
            graphics_heat: awake.and_then(heat),
            neural: busiest(&engines, neural),
            disk: self.disk(),
        }
    }

    fn disk(&self) -> Option<u64> {
        let mut value = PDH_FMT_COUNTERVALUE::default();
        let status =
            unsafe { PdhGetFormattedCounterValue(self.disk?, PDH_FMT_DOUBLE, None, &mut value) };
        (status == 0).then(|| unsafe { value.Anonymous.doubleValue }.max(0.0) as u64)
    }

    fn engines(&self) -> Engines {
        let Some(counter) = self.engines else {
            return Vec::new();
        };
        let (mut size, mut count) = (0, 0);
        let status = unsafe {
            PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, None)
        };
        if status != PDH_MORE_DATA || size == 0 {
            return Vec::new();
        }
        // Eight bytes each, so that the items are aligned.
        let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
        let items = buffer.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        unsafe {
            let status = PdhGetFormattedCounterArrayW(
                counter,
                PDH_FMT_DOUBLE,
                &mut size,
                &mut count,
                Some(items),
            );
            if status != 0 {
                return Vec::new();
            }
            std::slice::from_raw_parts(items, count as usize)
                .iter()
                .filter(|item| item.FmtValue.CStatus == 0)
                .filter_map(|item| {
                    let value = item.FmtValue.Anonymous.doubleValue;
                    Some((item.szName.to_string().ok()?, value))
                })
                .collect()
        }
    }
}

impl Drop for Counters {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.query) };
    }
}

/// Adds up the processes that share an engine and takes the busiest engine.
/// Names look like `pid_4_luid_0x0_0xD1A3_phys_0_eng_0_engtype_3D`.
fn busiest(engines: &[(String, f64)], wanted: impl Fn(Option<u32>) -> bool) -> Option<f32> {
    let mut sums: HashMap<_, f64> = HashMap::new();
    for (name, value) in engines {
        let adapter = adapter(name);
        if !name.contains("_engtype_") || !value.is_finite() || !wanted(adapter) {
            continue;
        }
        let engine = name.split_once("_phys_").map_or("", |(_, engine)| engine);
        *sums.entry((adapter, engine)).or_default() += value.max(0.0);
    }
    let most = sums.into_values().reduce(f64::max)?;
    Some(most.min(100.0) as f32)
}

fn is_busy(engines: &[(String, f64)], wanted: u32) -> bool {
    let busy = |(name, value): &(String, f64)| *value > 0.0 && adapter(name) == Some(wanted);
    engines.iter().any(busy)
}

/// The lower half of its number, which is enough to tell adapters apart.
fn adapter(name: &str) -> Option<u32> {
    let (_, rest) = name.split_once("_luid_")?;
    let low = rest.split('_').nth(1)?;
    u32::from_str_radix(low.trim_start_matches("0x"), 16).ok()
}

/// Bytes received and sent since startup by the network adapters that are in
/// use. Filters and tunnels on top of them would count everything twice.
pub fn network() -> Option<(u64, u64)> {
    const HARDWARE: u8 = 1;
    const FILTER: u8 = 2;
    const LOOPBACK: u32 = 24;
    let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    unsafe {
        if GetIfTable2(&mut table) != ERROR_SUCCESS || table.is_null() {
            return None;
        }
        let count = (*table).NumEntries as usize;
        let rows = std::slice::from_raw_parts((&raw const (*table).Table).cast(), count);
        let total = rows
            .iter()
            .filter(
                |row: &&windows::Win32::NetworkManagement::IpHelper::MIB_IF_ROW2| {
                    let flags = row.InterfaceAndOperStatusFlags._bitfield;
                    row.Type != LOOPBACK
                        && row.OperStatus == IfOperStatusUp
                        && flags & (HARDWARE | FILTER) == HARDWARE
                },
            )
            .fold((0, 0), |(down, up), row| {
                (down + row.InOctets, up + row.OutOctets)
            });
        FreeMibTable(table.cast::<c_void>());
        Some(total)
    }
}

fn nvidia() -> Option<LUID> {
    const NVIDIA: u32 = 0x10DE;
    let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1() }.ok()?;
    (0..8).find_map(|index| {
        let adapter = unsafe { factory.EnumAdapters1(index).ok()?.GetDesc1() }.ok()?;
        (adapter.VendorId == NVIDIA).then_some(adapter.AdapterLuid)
    })
}

/// AI processors are not graphics adapters, so only DXCore lists them.
fn neural_adapters() -> Vec<u32> {
    /// `DXCORE_HARDWARE_TYPE_ATTRIBUTE_NPU`, missing from the bindings.
    const NPU: GUID = GUID::from_u128(0xd46140c4_add7_451b_9e56_06fe8c3b58ed);
    let list = || -> windows::core::Result<IDXCoreAdapterList> {
        unsafe {
            let factory: IDXCoreAdapterFactory = DXCoreCreateAdapterFactory()?;
            factory.CreateAdapterList(&[NPU])
        }
    };
    let Ok(list) = list() else {
        return Vec::new();
    };
    let id = |index| unsafe {
        let adapter: IDXCoreAdapter = list.GetAdapter(index).ok()?;
        let mut id = LUID::default();
        let size = size_of::<LUID>();
        adapter
            .GetProperty(InstanceLuid, size, (&raw mut id).cast())
            .ok()?;
        Some(id.LowPart)
    };
    (0..unsafe { list.GetAdapterCount() })
        .filter_map(id)
        .collect()
}

/// Where Task Manager gets it from, as described in `d3dkmthk.h`. Only some
/// drivers can tell.
fn heat(id: LUID) -> Option<u32> {
    #[repr(C)]
    struct Open {
        id: LUID,
        adapter: u32,
    }
    #[repr(C)]
    struct Query {
        adapter: u32,
        kind: u32,
        data: *mut c_void,
        size: u32,
    }
    /// `D3DKMT_ADAPTER_PERFDATA`.
    #[repr(C)]
    #[derive(Default)]
    struct Performance {
        index: u32,
        memory: [u64; 5],
        fan: u32,
        power: u32,
        /// Tenths of a degree.
        temperature: u32,
        power_state_override: u8,
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn D3DKMTOpenAdapterFromLuid(open: *mut Open) -> i32;
        fn D3DKMTQueryAdapterInfo(query: *const Query) -> i32;
        fn D3DKMTCloseAdapter(adapter: *const u32) -> i32;
    }
    const PERFORMANCE: u32 = 62;
    let mut open = Open { id, adapter: 0 };
    let mut answer = Performance::default();
    let read = unsafe {
        if D3DKMTOpenAdapterFromLuid(&mut open) < 0 {
            return None;
        }
        let query = Query {
            adapter: open.adapter,
            kind: PERFORMANCE,
            data: (&raw mut answer).cast(),
            size: size_of::<Performance>() as u32,
        };
        let read = D3DKMTQueryAdapterInfo(&query) >= 0;
        D3DKMTCloseAdapter(&open.adapter);
        read
    };
    (read && answer.temperature > 0).then_some((answer.temperature + 5) / 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine(process: u32, adapter: &str, engine: &str, value: f64) -> (String, f64) {
        let name = format!("pid_{process}_luid_0x00000000_{adapter}_phys_0_{engine}");
        (name, value)
    }

    #[test]
    fn the_busiest_engine_counts_and_neural_ones_are_apart() {
        let engines = [
            engine(1, "0x0000D1A3", "eng_0_engtype_3D", 20.0),
            engine(2, "0x0000D1A3", "eng_0_engtype_3D", 15.0),
            engine(2, "0x0000D1A3", "eng_5_engtype_VideoDecode", 30.0),
            engine(3, "0x0000BEEF", "eng_0_engtype_Compute", 80.0),
            ("nonsense".into(), 99.0),
        ];
        let neural = |adapter| adapter == Some(0xBEEF);
        assert_eq!(busiest(&engines, |adapter| !neural(adapter)), Some(35.0));
        assert_eq!(busiest(&engines, neural), Some(80.0));
        assert_eq!(busiest(&engines, |adapter| adapter == Some(1)), None);
        assert!(is_busy(&engines, 0xD1A3) && !is_busy(&engines, 1));
        let full = [1, 2].map(|process| engine(process, "0x1", "eng_0_engtype_3D", 70.0));
        assert_eq!(busiest(&full, |_| true), Some(100.0));
    }

    #[test]
    fn reads_this_computer() {
        let counters = Counters::open().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(120));
        let load = counters.read();
        println!("{load:?} {:?} {:?}", network(), counters.neural);
        for percent in [load.graphics, load.neural].into_iter().flatten() {
            assert!((0.0..=100.0).contains(&percent));
        }
        assert!(load.graphics_heat.is_none_or(|heat| heat < 130));
    }
}
