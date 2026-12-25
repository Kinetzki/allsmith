//! Tells the router where areas join the pads of their nets (A175).

use std::cmp::Reverse;

use allsmith_copper_geometry::covered;
use allsmith_electronics_model::{Area, AreaKind, NetName};
use i_triangle::i_overlay::i_shape::int::shape::IntShapes;

use crate::{
    ground::Ground,
    labels::Label,
    lists::Lists,
    regions::{region, without},
    surfaces::polygon,
};

/// The router only learns the outlines, because all copper within them gives way to tracks and vias. Where another area
/// comes first, there is none for sure (A133).
pub fn write_planes(ground: &Ground, nets: &[NetName], structure: &mut Lists) {
    for area in &ground.state.board.areas {
        let Some(net) = area.kind.net().and_then(|net| nets.binary_search(net).ok()) else { continue };
        for (index, _) in ground.layers.iter().enumerate().filter(|(index, _)| ground.is_on(area.layers, *index)) {
            let others = ground.state.board.areas.iter().filter(|other| ground.is_on(other.layers, index));
            let first = others.filter(|other| comes_first(other, area));
            let taken: IntShapes<i64> = first.flat_map(|other| inside(other, ground)).collect();
            for shape in without(&inside(area, ground), &taken) {
                let mut rings = shape.iter().map(|ring| polygon(ring, Label::Layer(index)));
                let outline = rings.next().unwrap_or_default();
                structure.around(format_args!("plane {} ({outline})", Label::Net(net)), |plane| {
                    rings.for_each(|hole| plane.add(format_args!("window ({hole})")));
                });
            }
        }
    }
}

fn inside(area: &Area, ground: &Ground) -> IntShapes<i64> {
    if let AreaKind::Keepout { .. } = area.kind {
        return region(&area.outline, &area.cutouts, ground.origin);
    }
    covered(area).iter().flat_map(|piece| region(&piece.outline, &piece.holes, ground.origin)).collect()
}

fn comes_first(area: &Area, other: &Area) -> bool {
    match (&area.kind, &other.kind) {
        (AreaKind::Copper { net: a, priority: high, .. }, AreaKind::Copper { net: b, priority: low, .. }) => {
            a != b && (Reverse(*high), Reverse(area.id)) < (Reverse(*low), Reverse(other.id))
        }
        (AreaKind::Keepout { forbids }, _) => forbids.areas,
        (AreaKind::Copper { .. }, AreaKind::Keepout { .. }) => false,
    }
}
