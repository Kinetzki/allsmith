//! Finds where vias have no ring of copper around their hole. The rules are those of KiCad (A254).

use std::{
    cell::OnceCell,
    collections::{BTreeMap, HashMap},
};

use allsmith_electronics_model::{
    Area, AreaKind, Board, Bounds, CopperLayer, Layer, LayerSet, NetName, Patch, Via, ViaId, ViaRings,
};
use allsmith_electronics_state::BoardItem;

use crate::{CopperShape, RegionMap, covered, distance::overlap};

/// The copper layers that vias go through without a ring. In `shapes` they still have all rings, and `near` gives those
/// around a place by their position.
pub fn bare_vias(
    board: &Board,
    shapes: &[CopperShape],
    near: impl Fn(Bounds) -> Vec<usize>,
) -> BTreeMap<ViaId, LayerSet> {
    let mut bare = BTreeMap::new();
    if board.vias.iter().all(|via| via.rings == ViaRings::All) {
        return bare;
    }
    let drills: HashMap<ViaId, Drill> = board.vias.iter().map(|via| (via.id, Drill::of(board, via))).collect();
    let planes: Vec<Plane> = board.areas.iter().filter_map(|area| Plane::of(area)).collect();
    for via in board.vias.iter().filter(|via| via.rings != ViaRings::All) {
        let drill = &drills[&via.id];
        let around = drill.ring.bounds().map(&near).unwrap_or_default().into_iter().map(|index| &shapes[index]);
        let joined = around.filter(|shape| shape.net == via.net).map(|shape| drill.joined_by(shape, &drills));
        let ringed = joined.fold(drill.ringed.and(drill.within_own(&planes)), LayerSet::and);
        let left = drill.layers.without(ringed);
        if !left.is_empty() {
            bare.insert(via.id, left);
        }
    }
    bare
}

/// A via before anything is joined to it.
struct Drill<'a> {
    net: Option<&'a NetName>,
    /// Those that it goes through.
    layers: LayerSet,
    /// Those on which it has a ring in any case.
    ringed: LayerSet,
    ring: Patch,
    hole: Patch,
}

impl<'a> Drill<'a> {
    fn of(board: &Board, via: &'a Via) -> Self {
        let reached = CopperLayer::stack(board.copper_layers).filter(|layer| via.reaches(*layer)).map(Layer::Copper);
        let layers: LayerSet = reached.collect();
        let ringed = match via.rings {
            ViaRings::All => layers,
            ViaRings::Joined => LayerSet::default(),
            ViaRings::JoinedAndEnds => [via.from, via.to].map(Layer::Copper).into_iter().collect(),
        };
        let [ring, hole] = [via.diameter, via.hole].map(|width| Patch::disc(via.at, width.nm() / 2));
        Self { net: via.net.as_ref(), layers, ringed, ring, hole }
    }

    fn on(&self, layer: Layer) -> &Patch {
        if self.ringed.contains(layer) { &self.ring } else { &self.hole }
    }

    /// The layers of the shape, if it overlaps this via on any of them. As in KiCad, just meeting is not enough.
    fn joined_by(&self, shape: &CopperShape, drills: &HashMap<ViaId, Drill>) -> LayerSet {
        let overlaps = |layer: Layer| match shape.item {
            BoardItem::Track(_) | BoardItem::Pad { .. } => {
                shape.patches.iter().any(|patch| overlap(patch, self.on(layer)))
            }
            BoardItem::Via(id) => {
                let other = drills.get(&id).filter(|other| !std::ptr::eq(*other, self));
                other.is_some_and(|other| overlap(other.on(layer), self.on(layer)))
            }
            _ => false,
        };
        let shared: LayerSet = shape.layers.iter().filter(|layer| self.layers.contains(*layer)).collect();
        if shared.iter().any(overlaps) { shared } else { LayerSet::default() }
    }

    /// The layers on which an area of its net gets the space around the hole, whether or not any copper of it is left
    /// there. Areas without a net join nothing.
    fn within_own(&self, planes: &[Plane]) -> LayerSet {
        if self.net.is_none() {
            return LayerSet::default();
        }
        let around: Vec<_> = planes.iter().filter(|plane| plane.touches(&self.hole)).collect();
        let is_own = |layer: &Layer| {
            let here = around.iter().filter(|plane| plane.layers.contains(*layer));
            let first = here.max_by_key(|plane| (plane.priority, plane.net == self.net));
            first.is_some_and(|plane| plane.net == self.net)
        };
        self.layers.iter().filter(is_own).collect()
    }
}

struct Plane<'a> {
    area: &'a Area,
    net: Option<&'a NetName>,
    priority: u32,
    layers: LayerSet,
    bounds: Bounds,
    /// Only made for areas that lie around such a via.
    covered: OnceCell<RegionMap>,
}

impl<'a> Plane<'a> {
    fn of(area: &'a Area) -> Option<Self> {
        let AreaKind::Copper { net, priority, .. } = &area.kind else { return None };
        let bounds = Bounds::of(area.outline.iter().copied())?;
        let (net, covered) = (net.as_ref(), OnceCell::new());
        Some(Self { area, net, priority: *priority, layers: area.layers, bounds, covered })
    }

    fn touches(&self, hole: &Patch) -> bool {
        let covered = || self.covered.get_or_init(|| RegionMap::new(&covered(self.area)));
        hole.bounds().is_some_and(|bounds| bounds.grown(1).overlaps(&self.bounds))
            && !covered().touched_by(&hole.core, hole.radius).is_empty()
    }
}
