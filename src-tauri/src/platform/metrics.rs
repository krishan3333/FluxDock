//! Processor and memory load.

use std::mem::size_of;

use windows::Win32::{
    Foundation::FILETIME,
    System::{
        SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
        Threading::GetSystemTimes,
    },
};

use crate::system::Metrics;

/// Totals since startup, in 100 ns units across all processors.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct CpuTimes {
    idle: u64,
    total: u64,
}

impl CpuTimes {
    fn now() -> Option<Self> {
        let [mut idle, mut kernel, mut user] = [FILETIME::default(); 3];
        unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.ok()?;
        Some(Self {
            idle: ticks(idle),
            // Windows counts idle time as kernel time.
            total: ticks(kernel) + ticks(user),
        })
    }

    /// Percentage of the time since `earlier` that was not idle.
    fn load_since(self, earlier: Self) -> u8 {
        let total = self.total.saturating_sub(earlier.total);
        let idle = self.idle.saturating_sub(earlier.idle).min(total);
        if total == 0 {
            return 0;
        }
        ((total - idle) as f64 / total as f64 * 100.0).round() as u8
    }
}

fn ticks(time: FILETIME) -> u64 {
    u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime)
}

/// Load can only be measured between two moments; this remembers the first.
pub struct Sampler {
    previous: CpuTimes,
}

impl Sampler {
    pub fn start() -> Self {
        Self {
            previous: CpuTimes::now().unwrap_or_default(),
        }
    }

    pub fn sample(&mut self) -> Option<Metrics> {
        let now = CpuTimes::now()?;
        let cpu = now.load_since(self.previous);
        self.previous = now;

        let mut memory = MEMORYSTATUSEX {
            dwLength: size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        unsafe { GlobalMemoryStatusEx(&mut memory) }.ok()?;
        Some(Metrics {
            cpu,
            memory: memory.dwMemoryLoad.min(100) as u8,
            memory_used: memory.ullTotalPhys - memory.ullAvailPhys,
            memory_total: memory.ullTotalPhys,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_is_the_share_of_time_not_idle() {
        let at = |idle, total| CpuTimes { idle, total };
        assert_eq!(at(150, 200).load_since(at(100, 100)), 50);
        assert_eq!(at(200, 200).load_since(at(100, 100)), 0);
        assert_eq!(at(100, 200).load_since(at(100, 100)), 100);
        assert_eq!(at(100, 100).load_since(at(100, 100)), 0);
    }

    #[test]
    fn reads_this_computer() {
        let mut sampler = Sampler::start();
        std::thread::sleep(std::time::Duration::from_millis(60));
        let metrics = sampler.sample().unwrap();
        assert!(metrics.cpu <= 100 && (1..=100).contains(&metrics.memory));
        assert!(metrics.memory_used < metrics.memory_total);
    }
}
