//! Areas in which something must not lie.

use allsmith_electronics_model::{Forbidden, Keepout, Length};

use crate::{
    kinds::{self, ALLOWED, NOT_ALLOWED},
    write::list::Lists,
};

/// How KiCad marks the edge of areas on the screen.
const HATCHING: Length = Length::from_um(500);
/// Means nothing for an area without copper. KiCad writes these for a new one.
const USUAL_WIDTH: Length = Length::from_um(250);
const USUAL_SPOKES: Length = Length::from_um(500);

pub(super) fn write(lists: &mut Lists, keepout: &Keepout, id: &str) {
    lists.list("zone", |lists| {
        lists.layers_of_area(keepout.layers);
        lists.id(id);
        bans(lists, "", keepout.forbids);
        lists.list("polygon", |lists| lists.points(&keepout.outline));
    });
}

/// What such an area says between its id and its outline.
pub(in crate::write) fn bans(lists: &mut Lists, name: &str, mut forbids: Forbidden) {
    if !name.is_empty() {
        lists.named("name", &crate::escapes::protected(name));
    }
    hatching(lists);
    lists.list("connect_pads", |lists| lists.measured("clearance", Length::ZERO));
    lists.measured("min_thickness", USUAL_WIDTH);
    lists.list("keepout", |lists| {
        for (what, is_forbidden) in kinds::bans(&mut forbids) {
            lists.list(what, |lists| lists.word(if *is_forbidden { NOT_ALLOWED } else { ALLOWED }));
        }
    });
    lists.list("placement", |lists| {
        lists.flag("enabled", false);
        lists.named("sheetname", "");
    });
    lists.list("fill", |lists| {
        lists.measured("thermal_gap", USUAL_SPOKES);
        lists.measured("thermal_bridge_width", USUAL_SPOKES);
        lists.list("island_removal_mode", |lists| lists.count(0));
    });
}

/// `(hatch edge 0.5)`
pub(in crate::write) fn hatching(lists: &mut Lists) {
    lists.list("hatch", |lists| {
        lists.word("edge");
        lists.length(HATCHING);
    });
}
