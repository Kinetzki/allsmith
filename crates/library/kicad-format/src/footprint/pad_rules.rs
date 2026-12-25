//! What pads set for themselves instead of the board. Footprints can set the same for all of their pads.

use allsmith_electronics_model::{AreaJoin, PadRules};

use super::EDITOR;
use crate::{
    KicadError,
    kinds::Kind,
    reader::{List, shortened},
};

/// Up to this format, which came between KiCad 8 and 9, a zero meant that nothing is set.
const ZERO_IS_NOTHING: u32 = 20_240_201;
/// For a pad that does not choose how areas join it.
const AS_THE_AREA_SAYS: &str = "-1";

/// Whether the list is one of the rules. If so, it is read.
pub(super) fn takes(rules: &mut PadRules, list: &mut List<'_, '_>, format: u32) -> Result<bool, KicadError> {
    match list.name() {
        "clearance" => rules.clearance = set(list.length(EDITOR)?, format),
        "solder_mask_margin" => rules.mask_margin = set(list.length(EDITOR)?, format),
        "solder_paste_margin" => rules.paste_margin = set(list.length(EDITOR)?, format),
        "solder_paste_margin_ratio" | "solder_paste_ratio" => rules.paste_ratio = set(list.ratio()?, format),
        "zone_connect" => rules.area = read_join(list)?,
        "thermal_width" | "thermal_bridge_width" => rules.spoke_width = Some(list.length(EDITOR)?),
        "thermal_gap" => rules.spoke_gap = Some(list.length(EDITOR)?),
        _ => return Ok(false),
    }
    Ok(true)
}

fn set<T: Copy>(value: T, format: u32) -> Option<T>
where
    f64: From<T>,
{
    (format > ZERO_IS_NOTHING || f64::from(value) != 0.0).then_some(value)
}

fn read_join(list: &mut List<'_, '_>) -> Result<Option<AreaJoin>, KicadError> {
    let word = list.word()?;
    let join = AreaJoin::called(word.raw());
    if join.is_none() && word.raw() != AS_THE_AREA_SAYS {
        return Err(list.error_at(word, format!("`{}` is no way to join a copper area", shortened(word.raw()))));
    }
    Ok(join)
}

/// Fills in what the footprint sets for all pads. The spokes it names count for nothing in KiCad either.
pub(super) fn with_defaults(own: PadRules, footprint: &PadRules) -> PadRules {
    PadRules {
        clearance: own.clearance.or(footprint.clearance),
        mask_margin: own.mask_margin.or(footprint.mask_margin),
        paste_margin: own.paste_margin.or(footprint.paste_margin),
        paste_ratio: own.paste_ratio.or(footprint.paste_ratio),
        area: own.area.or(footprint.area),
        ..own
    }
}
