//! Decides when the battery deserves attention.

use serde::Serialize;

/// Percentages worth a warning while running on battery.
const WARNINGS: [u8; 3] = [20, 10, 5];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Battery {
    pub percent: u8,
    pub plugged_in: bool,
}

impl Battery {
    /// True when the charger was connected or removed, or a warning level was
    /// just reached. The first reading is never news.
    pub fn is_news(self, previous: Option<Battery>) -> bool {
        let Some(previous) = previous else {
            return false;
        };
        previous.plugged_in != self.plugged_in
            || !self.plugged_in
                && WARNINGS
                    .iter()
                    .any(|&level| previous.percent > level && self.percent <= level)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn battery(percent: u8, plugged_in: bool) -> Battery {
        Battery {
            percent,
            plugged_in,
        }
    }

    #[test]
    fn announces_the_charger_and_each_warning_once() {
        assert!(!battery(15, false).is_news(None));
        assert!(battery(60, true).is_news(Some(battery(60, false))));
        assert!(battery(60, false).is_news(Some(battery(60, true))));
        assert!(battery(20, false).is_news(Some(battery(21, false))));
        assert!(!battery(19, false).is_news(Some(battery(20, false))));
        assert!(battery(8, false).is_news(Some(battery(12, false))));
        assert!(!battery(20, true).is_news(Some(battery(21, true))));
        assert!(!battery(60, false).is_news(Some(battery(61, false))));
    }
}
