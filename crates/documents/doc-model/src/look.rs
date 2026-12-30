//! The colour of a part and what it is made of.

use std::{fmt, str::FromStr};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// sRGB. It is written as `#rrggbb`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(try_from = "String", into = "String")]
#[schemars(with = "String", extend("pattern" = "^#[0-9a-fA-F]{6}$"))]
#[ts(export, type = "string")]
pub struct Color(pub [u8; 3]);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Material {
    pub name: String,
    /// In kilograms per cubic metre.
    pub density: f64,
}

/// What people choose from, in groups, with the density in kilograms per cubic metre. The values are those of data
/// sheets and of the lists in other CAD programs.
pub const MATERIALS: [(&str, &[(&str, f64)]); 3] = [
    (
        "Metals",
        &[
            ("Steel", 7850.0),
            ("Stainless steel", 7930.0),
            ("Cast iron", 7200.0),
            ("Aluminum 6061", 2700.0),
            ("Aluminum 7075", 2810.0),
            ("Magnesium AZ91", 1810.0),
            ("Titanium grade 5", 4430.0),
            ("Brass", 8470.0),
            ("Bronze", 8800.0),
            ("Copper", 8940.0),
        ],
    ),
    (
        "For 3D printing",
        &[
            ("PLA", 1240.0),
            ("PETG", 1270.0),
            ("ABS", 1040.0),
            ("ASA", 1070.0),
            ("TPU 95A", 1220.0),
            ("Nylon PA12", 1010.0),
            ("Polycarbonate", 1190.0),
            ("Print resin", 1170.0),
        ],
    ),
    (
        "Others",
        &[
            ("Acetal (POM)", 1410.0),
            ("Acrylic", 1190.0),
            ("Silicone rubber", 1100.0),
            ("Carbon fiber plate", 1600.0),
            ("FR-4", 1850.0),
            ("Birch plywood", 700.0),
        ],
    ),
];

impl Material {
    /// One of `MATERIALS`, however its name is capitalized.
    pub fn listed(name: &str) -> Option<Self> {
        let mut listed = MATERIALS.iter().flat_map(|(_, group)| *group);
        let (name, density) = listed.find(|(known, _)| known.eq_ignore_ascii_case(name.trim()))?;
        Some(Self { name: (*name).to_owned(), density: *density })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoColor(String);

impl fmt::Display for NoColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} is no color, write it like #1e90ff", self.0)
    }
}

impl std::error::Error for NoColor {}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [red, green, blue] = self.0;
        write!(f, "#{red:02x}{green:02x}{blue:02x}")
    }
}

impl fmt::Debug for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl FromStr for Color {
    type Err = NoColor;

    fn from_str(text: &str) -> Result<Self, NoColor> {
        let digits = text.strip_prefix('#').filter(|digits| {
            // `from_str_radix` would also take a sign.
            digits.len() == 6 && digits.bytes().all(|digit| digit.is_ascii_hexdigit())
        });
        let number = digits.and_then(|digits| u32::from_str_radix(digits, 16).ok());
        let [_, red, green, blue] = number.ok_or_else(|| NoColor(text.to_owned()))?.to_be_bytes();
        Ok(Self([red, green, blue]))
    }
}

impl TryFrom<String> for Color {
    type Error = NoColor;

    fn try_from(text: String) -> Result<Self, NoColor> {
        text.parse()
    }
}

impl From<Color> for String {
    fn from(color: Color) -> Self {
        color.to_string()
    }
}
