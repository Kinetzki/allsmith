use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{Length, NetName, Ratio};

/// What copper and holes must keep to. Starts with KiCad's values (A130).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Rules {
    pub minimum: Minimums,
    /// For every net that no other class claims.
    pub default: NetClass,
    #[serde(default)]
    pub classes: Vec<NamedClass>,
}

/// What no net class can go below.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Minimums {
    pub clearance: Length,
    pub track_width: Length,
    pub via_diameter: Length,
    pub hole: Length,
    /// Copper left around a hole.
    pub ring: Length,
    pub copper_to_edge: Length,
    pub copper_to_hole: Length,
    pub hole_to_hole: Length,
    /// How many spokes at least join a pad to a copper area that meets it with spokes.
    #[serde(default = "two")]
    pub spokes: u8,
}

const fn two() -> u8 {
    2
}

/// What new tracks and vias start with, and the distance they keep from other nets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct NetClass {
    pub clearance: Length,
    pub track_width: Length,
    pub via_diameter: Length,
    pub via_hole: Length,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct NamedClass {
    pub name: String,
    pub class: NetClass,
    #[serde(default)]
    pub nets: Vec<NetName>,
}

/// How far the openings in solder mask and solder paste reach beyond a pad, for pads that do not say so themselves.
/// Starts with KiCad's values (A178).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Openings {
    pub mask_margin: Length,
    /// Usually zero or below, so that less paste is printed than the pad could take.
    pub paste_margin: Length,
    /// As a part of the pad's size, added to `paste_margin`.
    pub paste_ratio: Ratio,
    /// Whether solder mask covers vias, on the front and on the back.
    pub covers_vias: [bool; 2],
}

impl Default for Openings {
    fn default() -> Self {
        Self {
            mask_margin: Length::ZERO,
            paste_margin: Length::ZERO,
            paste_ratio: Ratio::ZERO,
            covers_vias: [true, true],
        }
    }
}

impl Default for Minimums {
    fn default() -> Self {
        Self {
            clearance: Length::ZERO,
            track_width: Length::from_um(100),
            via_diameter: Length::from_um(500),
            hole: Length::from_um(300),
            ring: Length::from_um(100),
            copper_to_edge: Length::from_um(500),
            copper_to_hole: Length::from_um(250),
            hole_to_hole: Length::from_um(250),
            spokes: two(),
        }
    }
}

impl Default for NetClass {
    fn default() -> Self {
        Self {
            clearance: Length::from_um(200),
            track_width: Length::from_um(200),
            via_diameter: Length::from_um(600),
            via_hole: Length::from_um(300),
        }
    }
}

impl Rules {
    /// The name of `default` for users, agents and KiCad.
    pub const DEFAULT: &str = "Default";

    pub fn class_of(&self, net: Option<&NetName>) -> &NetClass {
        let claimed = net.and_then(|net| self.classes.iter().find(|named| named.nets.contains(net)));
        claimed.map_or(&self.default, |named| &named.class)
    }
}
