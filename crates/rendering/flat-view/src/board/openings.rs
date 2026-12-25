//! Openings in solder mask and solder paste, as KiCad draws them.

use allsmith_electronics_model::{Layer, Openings, Patch, Side, Via};
use allsmith_electronics_state::PlacedPad;

/// Where a pad with an own shape is to be narrowed along its edge, all of it is drawn, because its patches cannot be
/// shrunk one by one.
pub fn of_pad(pad: &PlacedPad, layer: Layer, openings: &Openings) -> Vec<Patch> {
    let opening = match layer {
        Layer::Paste(_) => pad.pad.paste_opening(openings),
        _ => pad.pad.mask_opening(openings),
    };
    let not_narrowed = opening.narrowed.into_iter().flat_map(|(patches, _)| patches);
    opening.patches.into_iter().chain(not_narrowed).map(|patch| patch.placed(&pad.frame)).collect()
}

/// Those of a via that solder mask does not cover.
pub fn of_via(via: &Via, openings: &Openings) -> impl Iterator<Item = (Layer, Patch)> {
    let radius = via.diameter.nm() / 2 + openings.mask_margin.nm();
    let sides = [Side::Front, Side::Back].into_iter().zip(openings.covers_vias);
    sides
        .filter(move |(side, is_covered)| !is_covered && radius > 0 && via.reaches(side.copper()))
        .map(move |(side, _)| (Layer::Mask(side), Patch::disc(via.at, radius)))
}
