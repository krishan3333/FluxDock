//! Decides which pixels of the mostly transparent dock window are solid.

use std::sync::{
    atomic::{AtomicBool, AtomicI64, Ordering},
    Mutex, PoisonError,
};

use serde::Deserialize;

/// A rounded rectangle the UI occupies, in physical pixels within its window.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Region {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub radius: f32,
    /// Whether to blur the desktop behind it.
    pub blur: bool,
}

impl Region {
    fn contains(&self, x: f32, y: f32) -> bool {
        let (x, y) = (x - self.x, y - self.y);
        if x < 0.0 || y < 0.0 || x >= self.width || y >= self.height {
            return false;
        }
        let radius = self.radius.min(self.width / 2.0).min(self.height / 2.0);
        // Distance past the centre of the nearest corner's circle.
        let dx = (radius - x).max(x - (self.width - radius)).max(0.0);
        let dy = (radius - y).max(y - (self.height - radius)).max(0.0);
        dx * dx + dy * dy <= radius * radius
    }
}

/// Shared between the UI, which reports shapes, and the pointer watcher.
#[derive(Default)]
pub struct HitRegions {
    window: AtomicI64,
    regions: Mutex<Vec<Region>>,
    /// Where the pointer keeps an auto-hiding dock out, or brings it back.
    near: Mutex<Option<Region>>,
    /// Something is dragged over the window, by another program as a rule.
    receiving: AtomicBool,
}

impl HitRegions {
    pub fn set_window(&self, handle: i64) {
        self.window.store(handle, Ordering::Release);
    }

    pub fn window(&self) -> Option<i64> {
        Some(self.window.load(Ordering::Acquire)).filter(|&handle| handle != 0)
    }

    pub fn set(&self, regions: Vec<Region>, near: Option<Region>) {
        *self.regions.lock().unwrap_or_else(PoisonError::into_inner) = regions;
        *self.near.lock().unwrap_or_else(PoisonError::into_inner) = near;
    }

    /// Returns what it was before.
    pub fn set_receiving(&self, receiving: bool) -> bool {
        self.receiving.swap(receiving, Ordering::Relaxed)
    }

    pub fn is_receiving(&self) -> bool {
        self.receiving.load(Ordering::Relaxed)
    }

    pub fn is_near(&self, x: f32, y: f32) -> bool {
        self.near
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some_and(|zone| zone.contains(x, y))
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        self.regions
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .any(|region| region.contains(x, y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn region(x: f32) -> Region {
        Region {
            x,
            y: 50.0,
            width: 100.0,
            height: 56.0,
            radius: 26.0,
            blur: true,
        }
    }

    #[test]
    fn rounded_corners_and_gaps_are_click_through() {
        let hits = HitRegions::default();
        let bottom = Region {
            y: 638.0,
            height: 2.0,
            radius: 0.0,
            ..region(0.0)
        };
        hits.set(vec![region(0.0), region(108.0)], Some(bottom));
        assert!(hits.is_near(0.5, 639.5) && !hits.contains(0.5, 639.5));
        assert!(!hits.is_near(50.0, 78.0));
        assert!(hits.contains(50.0, 78.0));
        assert!(hits.contains(50.0, 50.0)); // Top edge.
        assert!(hits.contains(0.5, 78.0)); // Left edge.
        assert!(!hits.contains(1.0, 51.0)); // Outside the rounded corner.
        assert!(!hits.contains(99.0, 105.0));
        assert!(!hits.contains(104.0, 78.0)); // Between capsules.
        assert!(hits.contains(150.0, 78.0));
        assert!(!hits.contains(50.0, 20.0));
    }

    #[test]
    fn oversized_radius_is_limited() {
        let pill = Region {
            radius: 999.0,
            ..region(0.0)
        };
        assert!(pill.contains(50.0, 78.0));
        assert!(!pill.contains(2.0, 52.0));
    }
}
