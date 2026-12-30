//! What holds for the whole board. What an edit leaves out stays as it is.

use std::collections::BTreeSet;

use allsmith_electronics_model::{
    BoardEdit, CopperThickness, Length, Minimums, NamedClass, NetClass, NetName, Openings, Quantity, Ratio, Rules,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::desk::Desk;
use crate::{arguments::or_null, errors, tool::Outcome};

/// What you leave out stays as it is, here and in all other edits that set something.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(inline)]
pub struct SetLayers {
    /// An even number from 2 to 32.
    copper_layers: Option<u8>,
    /// Of the whole board.
    thickness: Option<Length>,
    /// How thick the copper of the finished board is on the front and back, 0.035 for 1 oz.
    outer_copper: Option<Length>,
    /// The same for all layers between them.
    inner_copper: Option<Length>,
}

impl SetLayers {
    pub fn resolve(self, desk: &Desk) -> BoardEdit {
        let board = desk.board();
        let CopperThickness { outer, inner } = board.copper_thickness;
        BoardEdit::SetLayers {
            copper_layers: self.copper_layers.unwrap_or(board.copper_layers),
            thickness: self.thickness.unwrap_or(board.thickness),
            copper_thickness: CopperThickness {
                outer: self.outer_copper.unwrap_or(outer),
                inner: self.inner_copper.unwrap_or(inner),
            },
        }
    }
}

/// What holds for all nets. No net class can go below the sizes.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(inline)]
pub struct SetMinimums {
    clearance: Option<Length>,
    track_width: Option<Length>,
    via_diameter: Option<Length>,
    hole: Option<Length>,
    /// Copper left around a hole.
    ring: Option<Length>,
    copper_to_edge: Option<Length>,
    copper_to_hole: Option<Length>,
    hole_to_hole: Option<Length>,
    /// How many spokes at least join a pad to a copper area, where they meet with spokes.
    spokes: Option<u8>,
    /// By how many kelvin copper may get warmer from the currents of the classes, from 10 to 100. 10 unless you set it.
    warmer_by: Option<u8>,
}

impl SetMinimums {
    pub fn resolve(self, desk: &Desk) -> BoardEdit {
        let mut rules = desk.board().rules.clone();
        let before = rules.minimum;
        rules.minimum = Minimums {
            clearance: self.clearance.unwrap_or(before.clearance),
            track_width: self.track_width.unwrap_or(before.track_width),
            via_diameter: self.via_diameter.unwrap_or(before.via_diameter),
            hole: self.hole.unwrap_or(before.hole),
            ring: self.ring.unwrap_or(before.ring),
            copper_to_edge: self.copper_to_edge.unwrap_or(before.copper_to_edge),
            copper_to_hole: self.copper_to_hole.unwrap_or(before.copper_to_hole),
            hole_to_hole: self.hole_to_hole.unwrap_or(before.hole_to_hole),
            spokes: self.spokes.unwrap_or(before.spokes),
        };
        rules.warmer_by = self.warmer_by.unwrap_or(rules.warmer_by);
        BoardEdit::SetRules { rules }
    }
}

/// How far the nets of a class keep from others, and the sizes that their new tracks and vias get. A new name makes a
/// new class, which starts with the values of `Default`.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(inline)]
pub struct SetClass {
    /// `Default` is the class of all nets that are in no other one.
    name: String,
    clearance: Option<Length>,
    track_width: Option<Length>,
    via_diameter: Option<Length>,
    via_hole: Option<Length>,
    /// In ampere, steady or RMS, that each of the nets carries. get_problems then names tracks and vias that are too
    /// narrow for it, and use_board_tool can widen them. Null takes it away.
    #[serde(default, deserialize_with = "or_null")]
    current: Option<Option<Quantity>>,
    /// True for fast signals, such as USB and clocks. On a board with two layers get_problems then names the tracks that
    /// cross a cut in the ground on the other side. With more layers it does so for all nets.
    needs_ground: Option<bool>,
    /// All nets of the class. They leave the one they were in before.
    nets: Option<Vec<NetName>>,
}

impl SetClass {
    pub fn resolve(self, desk: &Desk) -> Outcome<BoardEdit> {
        let mut rules = desk.board().rules.clone();
        if self.name == Rules::DEFAULT {
            if self.nets.is_some() {
                return Err(errors::invalid("nets: Default takes every net that no other class has"));
            }
            rules.default = self.changed(rules.default);
            return Ok(BoardEdit::SetRules { rules });
        }
        if let Some(nets) = &self.nets {
            nets.iter().try_for_each(|net| desk.check_net(net))?;
            let taken: BTreeSet<&NetName> = nets.iter().collect();
            rules.classes.iter_mut().for_each(|class| class.nets.retain(|net| !taken.contains(net)));
        }
        let place = rules.classes.iter().position(|class| class.name == self.name).unwrap_or_else(|| {
            rules.classes.push(NamedClass { name: self.name.clone(), class: rules.default, nets: Vec::new() });
            rules.classes.len() - 1
        });
        let named = &mut rules.classes[place];
        named.class = self.changed(named.class);
        named.nets = self.nets.unwrap_or_else(|| std::mem::take(&mut named.nets));
        Ok(BoardEdit::SetRules { rules })
    }

    fn changed(&self, class: NetClass) -> NetClass {
        NetClass {
            clearance: self.clearance.unwrap_or(class.clearance),
            track_width: self.track_width.unwrap_or(class.track_width),
            via_diameter: self.via_diameter.unwrap_or(class.via_diameter),
            via_hole: self.via_hole.unwrap_or(class.via_hole),
            current: self.current.unwrap_or(class.current),
            needs_ground: self.needs_ground.unwrap_or(class.needs_ground),
        }
    }
}

/// Its nets belong to `Default` from then on.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(inline)]
pub struct DeleteClass {
    name: String,
}

impl DeleteClass {
    pub fn resolve(self, desk: &Desk) -> Outcome<BoardEdit> {
        let mut rules = desk.board().rules.clone();
        let place = rules.classes.iter().position(|class| class.name == self.name);
        let missing = || errors::error("NOT_FOUND", format!("the board has no net class `{}` to delete", self.name));
        rules.classes.remove(place.ok_or_else(missing)?);
        Ok(BoardEdit::SetRules { rules })
    }
}

/// How far the openings in solder mask and solder paste reach beyond the pads. Below 0, they are smaller.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(inline)]
pub struct SetOpenings {
    mask_margin: Option<Length>,
    paste_margin: Option<Length>,
    /// As a part of the pad's size, added to `paste_margin`.
    paste_ratio: Option<Ratio>,
    /// Whether solder mask covers vias, on the front and on the back.
    covers_vias: Option<[bool; 2]>,
}

impl SetOpenings {
    pub fn resolve(self, desk: &Desk) -> BoardEdit {
        let before = desk.board().openings;
        BoardEdit::SetOpenings {
            openings: Openings {
                mask_margin: self.mask_margin.unwrap_or(before.mask_margin),
                paste_margin: self.paste_margin.unwrap_or(before.paste_margin),
                paste_ratio: self.paste_ratio.unwrap_or(before.paste_ratio),
                covers_vias: self.covers_vias.unwrap_or(before.covers_vias),
            },
        }
    }
}
