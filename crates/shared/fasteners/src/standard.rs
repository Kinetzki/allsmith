use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ScrewSize;

/// Usual lengths of screws and standoffs.
const LENGTHS: [f64; 20] = [
    3.0, 4.0, 5.0, 6.0, 8.0, 10.0, 12.0, 14.0, 16.0, 18.0, 20.0, 25.0, 30.0, 35.0, 40.0, 45.0, 50.0, 60.0, 80.0, 100.0,
];

/// What is made by the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum StandardKind {
    /// ISO 4762
    CapScrew,
    /// ISO 7380-1, M3 to M10
    ButtonHeadScrew,
    /// ISO 10642, M2 to M10
    CountersunkScrew,
    /// ISO 4017
    HexagonScrew,
    /// ISO 4032
    Nut,
    /// ISO 7089
    Washer,
    /// Of brass, to be melted into plastic, M2 to M6
    Insert,
    /// A hexagonal post with a thread, M2 to M6
    Standoff,
}

impl StandardKind {
    pub const ALL: [Self; 8] = [
        Self::CapScrew,
        Self::ButtonHeadScrew,
        Self::CountersunkScrew,
        Self::HexagonScrew,
        Self::Nut,
        Self::Washer,
        Self::Insert,
        Self::Standoff,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::CapScrew => "Cap screw",
            Self::ButtonHeadScrew => "Button head screw",
            Self::CountersunkScrew => "Countersunk screw",
            Self::HexagonScrew => "Hexagon screw",
            Self::Nut => "Nut",
            Self::Washer => "Washer",
            Self::Insert => "Insert",
            Self::Standoff => "Standoff",
        }
    }

    pub fn norm(self) -> Option<&'static str> {
        match self {
            Self::CapScrew => Some("ISO 4762"),
            Self::ButtonHeadScrew => Some("ISO 7380-1"),
            Self::CountersunkScrew => Some("ISO 10642"),
            Self::HexagonScrew => Some("ISO 4017"),
            Self::Nut => Some("ISO 4032"),
            Self::Washer => Some("ISO 7089"),
            Self::Insert | Self::Standoff => None,
        }
    }

    pub fn is_made_in(self, size: &ScrewSize) -> bool {
        match self {
            Self::CapScrew | Self::HexagonScrew | Self::Nut | Self::Washer => true,
            Self::ButtonHeadScrew => size.button.is_some(),
            Self::CountersunkScrew => size.countersunk.is_some(),
            Self::Insert => size.insert.is_some(),
            Self::Standoff => size.standoff.is_some(),
        }
    }

    /// Whether it is chosen how long it is. The table says it for all others.
    pub fn has_length(self) -> bool {
        !matches!(self, Self::Nut | Self::Washer | Self::Insert)
    }

    /// From about one and a half to ten times the diameter, as in the norms of screws.
    pub fn usual_lengths(self, size: &ScrewSize) -> Vec<f64> {
        let usual = 1.5 * size.diameter..=10.0 * size.diameter;
        LENGTHS.into_iter().filter(|length| self.has_length() && usual.contains(length)).collect()
    }
}
