//! Where each part of the dock is. Mirrors `Places` in `src/types/ipc.ts`.

use serde::{Deserialize, Serialize};

use crate::system::Widget;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Piece {
    Cpu,
    Memory,
    Network,
    Speed,
    Volume,
    Microphone,
    Battery,
    Language,
    Clock,
    Weather,
    Island,
    Launcher,
    Apps,
    Tray,
    Bin,
    Controls,
}

impl Piece {
    const ALL: [Self; 16] = [
        Self::Cpu,
        Self::Memory,
        Self::Network,
        Self::Speed,
        Self::Volume,
        Self::Microphone,
        Self::Battery,
        Self::Language,
        Self::Clock,
        Self::Weather,
        Self::Island,
        Self::Launcher,
        Self::Apps,
        Self::Tray,
        Self::Bin,
        Self::Controls,
    ];
}

impl From<Widget> for Piece {
    fn from(widget: Widget) -> Self {
        match widget {
            Widget::Cpu => Self::Cpu,
            Widget::Memory => Self::Memory,
            Widget::Network => Self::Network,
            Widget::Speed => Self::Speed,
            Widget::Volume => Self::Volume,
            Widget::Microphone => Self::Microphone,
            Widget::Battery => Self::Battery,
            Widget::Language => Self::Language,
            Widget::Clock => Self::Clock,
            Widget::Weather => Self::Weather,
        }
    }
}

/// Holds every part exactly once, hidden ones too, so that they come back where
/// they were. `left` and `right` are at the edges of the screen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Places {
    pub left: Vec<Piece>,
    pub center: Vec<Piece>,
    pub right: Vec<Piece>,
}

impl Default for Places {
    fn default() -> Self {
        Self {
            left: Vec::new(),
            center: Piece::ALL.into(),
            right: Vec::new(),
        }
    }
}

impl Places {
    fn zones(&mut self) -> [&mut Vec<Piece>; 3] {
        [&mut self.left, &mut self.center, &mut self.right]
    }

    fn position(&self, piece: Piece) -> Option<usize> {
        let mut all = self.left.iter().chain(&self.center).chain(&self.right);
        all.position(|other| *other == piece)
    }

    /// Drops repeated parts and puts missing ones after their usual neighbour.
    pub fn tidy(&mut self) {
        let mut seen = Vec::new();
        for zone in self.zones() {
            zone.retain(|piece| {
                let new = !seen.contains(piece);
                seen.push(*piece);
                new
            });
        }
        let mut before = None;
        for piece in Piece::ALL {
            if !seen.contains(&piece) {
                let neighbour = self.zones().into_iter().find_map(|zone| {
                    let index = zone.iter().position(|other| Some(*other) == before)?;
                    Some((zone, index + 1))
                });
                match neighbour {
                    Some((zone, index)) => zone.insert(index, piece),
                    None => self.center.insert(0, piece),
                }
            }
            before = Some(piece);
        }
    }

    pub fn sort(&self, widgets: &mut [Widget]) {
        widgets.sort_by_key(|widget| self.position((*widget).into()));
    }

    /// Gives the widgets this order, using the places they have now.
    pub fn follow(&mut self, widgets: &[Widget]) {
        let mut next = widgets.iter().copied().map(Piece::from);
        let moving: Vec<_> = widgets.iter().copied().map(Piece::from).collect();
        for zone in self.zones() {
            for piece in zone {
                if moving.contains(piece) {
                    *piece = next.next().unwrap_or(*piece);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holds_every_part_once() {
        let mut places = Places {
            left: vec![Piece::Clock, Piece::Clock],
            center: vec![Piece::Apps, Piece::Clock],
            right: vec![Piece::Controls],
        };
        places.tidy();
        let mut all = [&places.left[..], &places.center, &places.right].concat();
        assert_eq!(all.len(), Piece::ALL.len());
        all.dedup();
        assert_eq!(all.len(), Piece::ALL.len());
        // The weather and the island usually follow the clock, and the tray the
        // applications.
        assert_eq!(
            places.left[..3],
            [Piece::Clock, Piece::Weather, Piece::Island]
        );
        assert!(places
            .center
            .ends_with(&[Piece::Apps, Piece::Tray, Piece::Bin]));
        assert_eq!(places.right, [Piece::Controls]);

        let mut usual = Places::default();
        usual.tidy();
        assert_eq!(usual, Places::default());
    }

    #[test]
    fn widgets_trade_places_without_leaving_them() {
        let mut places = Places::default();
        places.center.retain(|piece| *piece != Piece::Clock);
        places.left.push(Piece::Clock);
        // Volume is hidden and stays where it is.
        places.follow(&[Widget::Cpu, Widget::Clock, Widget::Memory]);
        assert_eq!(places.left, [Piece::Cpu]);
        assert_eq!(
            places.center[..4],
            [Piece::Clock, Piece::Memory, Piece::Network, Piece::Speed]
        );
        let mut widgets = [Widget::Memory, Widget::Cpu, Widget::Clock];
        places.sort(&mut widgets);
        assert_eq!(widgets, [Widget::Cpu, Widget::Clock, Widget::Memory]);
    }
}
