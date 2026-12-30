//! What a fit by ISO 286 allows. The numbers are those of ISO 286-1, tables 1 and 2.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Capital letters are for holes, small ones for shafts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[ts(export)]
pub enum Fit {
    #[serde(rename = "H7")]
    HoleH7,
    #[serde(rename = "H8")]
    HoleH8,
    #[serde(rename = "f7")]
    ShaftF7,
    #[serde(rename = "g6")]
    ShaftG6,
    #[serde(rename = "h6")]
    ShaftH6,
    #[serde(rename = "k6")]
    ShaftK6,
    #[serde(rename = "n6")]
    ShaftN6,
    #[serde(rename = "p6")]
    ShaftP6,
    #[serde(rename = "s6")]
    ShaftS6,
}

/// One step of sizes. All but `up_to` is in micrometres.
struct Row {
    /// Up to and including this size in millimetres.
    up_to: f64,
    /// Widths of the grades 6, 7 and 8.
    grades: [i32; 3],
    /// Upper deviations of the shafts f and g.
    below: [i32; 2],
    /// Lower deviations of the shafts k, n, p and s.
    above: [i32; 4],
}

const fn row(up_to: f64, grades: [i32; 3], below: [i32; 2], above: [i32; 4]) -> Row {
    Row { up_to, grades, below, above }
}

const ROWS: [Row; 10] = [
    row(3.0, [6, 10, 14], [-6, -2], [0, 4, 6, 14]),
    row(6.0, [8, 12, 18], [-10, -4], [1, 8, 12, 19]),
    row(10.0, [9, 15, 22], [-13, -5], [1, 10, 15, 23]),
    row(18.0, [11, 18, 27], [-16, -6], [1, 12, 18, 28]),
    row(30.0, [13, 21, 33], [-20, -7], [2, 15, 22, 35]),
    row(50.0, [16, 25, 39], [-25, -9], [2, 17, 26, 43]),
    row(65.0, [19, 30, 46], [-30, -10], [2, 20, 32, 53]),
    row(80.0, [19, 30, 46], [-30, -10], [2, 20, 32, 59]),
    row(100.0, [22, 35, 54], [-36, -12], [3, 23, 37, 71]),
    row(120.0, [22, 35, 54], [-36, -12], [3, 23, 37, 79]),
];

/// A measured size may stray this far from the one it stands for.
const NOISE: f64 = 1e-6;

impl Fit {
    pub const ALL: [Self; 9] = [
        Self::HoleH7,
        Self::HoleH8,
        Self::ShaftF7,
        Self::ShaftG6,
        Self::ShaftH6,
        Self::ShaftK6,
        Self::ShaftN6,
        Self::ShaftP6,
        Self::ShaftS6,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Self::HoleH7 => "H7",
            Self::HoleH8 => "H8",
            Self::ShaftF7 => "f7",
            Self::ShaftG6 => "g6",
            Self::ShaftH6 => "h6",
            Self::ShaftK6 => "k6",
            Self::ShaftN6 => "n6",
            Self::ShaftP6 => "p6",
            Self::ShaftS6 => "s6",
        }
    }

    /// The upper and the lower deviation of a size, all in millimetres. Nothing for sizes over 120 mm.
    pub fn deviations(self, size: f64) -> Option<[f64; 2]> {
        let Row { grades: [grade_6, grade_7, grade_8], below: [f, g], above: [k, n, p, s], .. } =
            *ROWS.iter().find(|row| size <= row.up_to + NOISE)?;
        let down_from = |upper: i32, grade: i32| [upper, upper - grade];
        let up_from = |lower: i32, grade: i32| [lower + grade, lower];
        let micrometres = match self {
            Self::HoleH7 => up_from(0, grade_7),
            Self::HoleH8 => up_from(0, grade_8),
            Self::ShaftF7 => down_from(f, grade_7),
            Self::ShaftG6 => down_from(g, grade_6),
            Self::ShaftH6 => down_from(0, grade_6),
            Self::ShaftK6 => up_from(k, grade_6),
            Self::ShaftN6 => up_from(n, grade_6),
            Self::ShaftP6 => up_from(p, grade_6),
            Self::ShaftS6 => up_from(s, grade_6),
        };
        Some(micrometres.map(|deviation| f64::from(deviation) / 1000.0))
    }
}
