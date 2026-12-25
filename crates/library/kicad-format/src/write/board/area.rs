//! Areas of copper as they are filled, and areas in which something is forbidden.

use allsmith_electronics_model::{Area, AreaFill, AreaJoin, AreaKind, Islands, Layer};
use allsmith_electronics_state::FilledArea;

use super::slits::in_one_line;
use crate::{
    escapes,
    write::{
        footprint::{bans, hatching},
        list::Lists,
        nets::NetNames,
    },
};

/// `filled` holds the copper of this area, layer by layer.
pub fn write(lists: &mut Lists, area: &Area, filled: &[&FilledArea], names: &NetNames) {
    lists.list("zone", |lists| {
        if let Some(net) = area.kind.net() {
            lists.net(Some(net), names);
        }
        lists.layers_of_area(area.layers);
        lists.id(&area.id.to_string());
        match &area.kind {
            AreaKind::Keepout { forbids } => bans(lists, &area.name, *forbids),
            AreaKind::Copper { priority, fill, .. } => {
                if !area.name.is_empty() {
                    lists.named("name", &escapes::protected(&area.name));
                }
                hatching(lists);
                if *priority > 0 {
                    lists.list("priority", |lists| lists.count(*priority));
                }
                write_fill(lists, fill);
            }
        }
        for ring in std::iter::once(&area.outline).chain(&area.cutouts) {
            lists.list("polygon", |lists| lists.points(ring));
        }
        for filled in filled {
            for piece in &filled.pieces {
                lists.list("filled_polygon", |lists| {
                    lists.layer(Layer::Copper(filled.layer));
                    lists.points(&in_one_line(piece));
                });
            }
        }
    });
}

fn write_fill(lists: &mut Lists, fill: &AreaFill) {
    lists.list("connect_pads", |lists| {
        match fill.pads {
            AreaJoin::Spokes => {}
            AreaJoin::SpokesForHoles => lists.word("thru_hole_only"),
            AreaJoin::Solid => lists.word("yes"),
            AreaJoin::None => lists.word("no"),
        }
        lists.measured("clearance", fill.clearance);
    });
    lists.measured("min_thickness", fill.min_width);
    lists.list("fill", |lists| {
        lists.word("yes");
        lists.measured("thermal_gap", fill.spoke_gap);
        lists.measured("thermal_bridge_width", fill.spoke_width);
        let islands = match fill.islands {
            Islands::Remove => 0,
            Islands::Keep => 1,
        };
        lists.list("island_removal_mode", |lists| lists.count(islands));
    });
}
