use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What a length of 1 in a DXF file can mean.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[ts(export, rename = "FlatFileUnit")]
pub enum Unit {
    #[serde(rename = "mm")]
    Millimetre,
    #[serde(rename = "cm")]
    Centimetre,
    #[serde(rename = "m")]
    Metre,
    /// A thousandth of an inch.
    #[serde(rename = "mil")]
    Mil,
    #[serde(rename = "in")]
    Inch,
    #[serde(rename = "ft")]
    Foot,
}

impl Unit {
    /// As in `$INSUNITS`. Nobody draws parts in the others, such as miles, so they count as not named.
    pub(super) fn of_code(code: i64) -> Option<Self> {
        match code {
            1 => Some(Self::Inch),
            2 => Some(Self::Foot),
            4 => Some(Self::Millimetre),
            5 => Some(Self::Centimetre),
            6 => Some(Self::Metre),
            9 => Some(Self::Mil),
            _ => None,
        }
    }

    pub fn millimetres(self) -> f64 {
        match self {
            Self::Millimetre => 1.0,
            Self::Centimetre => 10.0,
            Self::Metre => 1000.0,
            Self::Mil => 0.0254,
            Self::Inch => 25.4,
            Self::Foot => 304.8,
        }
    }
}
