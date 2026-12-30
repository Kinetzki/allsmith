//! Finds out which vias share a current, and whether their walls are enough for it (A794).

use std::{
    collections::{BTreeMap, HashMap},
    f64::consts::PI,
};

use allsmith_copper_geometry::{Copper, Piece, distance};
use allsmith_electronics_model::{CopperLayer, Layer, NetName, Patch, Via, ViaId};
use allsmith_electronics_state::BoardItem;

use super::{Demand, NEARLY};
use crate::ground::Ground;

/// How thick the copper in a via is on average, in millimetres.
const WALL: f64 = 0.018;
/// Vias that lie further apart do not share a current.
const TOGETHER: f64 = 5e6;

/// Vias that lead a current from one piece of copper to another.
pub struct Crossing<'a> {
    pub vias: Vec<&'a Via>,
    /// Of the copper in their walls together, in square millimetres, and how much of it they need.
    section: f64,
    needed: f64,
}

impl<'a> Crossing<'a> {
    fn of(joints: &[Joint<'a>]) -> Self {
        let mut vias: Vec<_> = joints.iter().map(|joint| joint.via).collect();
        vias.sort_unstable_by_key(|via| via.id);
        let section = vias.iter().map(|via| wall(via)).sum();
        Self { vias, section, needed: joints.iter().map(|joint| joint.needed).fold(f64::INFINITY, f64::min) }
    }

    /// Of what they need, how much there is.
    pub fn share(&self) -> f64 {
        self.section / self.needed
    }
}

/// The section of the copper in a via, in square millimetres.
fn wall(via: &Via) -> f64 {
    PI * (via.hole.mm() - WALL).max(0.0) * WALL
}

/// Where too few vias join the copper of a net. The place that misses the most comes first.
pub fn too_few<'a>(ground: &Ground, demand: &Demand, vias: &[&'a Via]) -> Vec<Crossing<'a>> {
    // For most signals each via is enough alone.
    if vias.iter().all(|via| wall(via) >= demand.largest_section() * NEARLY) {
        return Vec::new();
    }
    let islands = Islands::of(ground.copper, demand.net);
    let mut between: BTreeMap<[usize; 2], Vec<Joint>> = BTreeMap::new();
    for via in vias {
        let sides = islands.joined_by(via, ground, demand);
        let needed = sides.values().map(|side| side.needed).fold(f64::INFINITY, f64::min);
        for (one, side) in &sides {
            for (other, beyond) in sides.range(one + 1..) {
                let joint = Joint { via, joins_areas: side.is_area && beyond.is_area, needed };
                between.entry([*one, *other]).or_default().push(joint);
            }
        }
    }
    let crossings = between.into_values().flat_map(together).map(|joints| Crossing::of(&joints));
    // More than two pieces of copper can meet at the same vias.
    let ids = |crossing: &Crossing| crossing.vias.iter().map(|via| via.id).collect::<Vec<ViaId>>();
    let crossings: BTreeMap<_, _> = crossings.map(|crossing| (ids(&crossing), crossing)).collect();
    let mut few: Vec<_> = crossings.into_values().filter(|crossing| crossing.share() < NEARLY).collect();
    few.sort_by(|a, b| a.share().total_cmp(&b.share()));
    few
}

/// A via between two pieces of copper.
struct Joint<'a> {
    via: &'a Via,
    /// Areas spread a current over all vias between them.
    joins_areas: bool,
    needed: f64,
}

impl Joint<'_> {
    fn helps(&self, other: &Self) -> bool {
        (self.joins_areas && other.joins_areas) || self.via.at.distance(other.via.at) <= TOGETHER
    }
}

/// Those that share a current, one by the other.
fn together(mut joints: Vec<Joint>) -> Vec<Vec<Joint>> {
    let mut groups = Vec::new();
    while let Some(first) = joints.pop() {
        let mut group = vec![first];
        let mut next = 0;
        while next < group.len() {
            let helping: Vec<_> = joints.extract_if(.., |joint| group[next].helps(joint)).collect();
            group.extend(helping);
            next += 1;
        }
        groups.push(group);
    }
    groups
}

/// The copper of a net that stays together without its vias, by number.
#[derive(Default)]
struct Islands {
    /// By their position in `Copper::shapes`, without the vias.
    shapes: HashMap<usize, usize>,
    pieces: HashMap<Piece, usize>,
}

/// One of the pieces of copper that a via joins.
struct Side {
    is_area: bool,
    /// The section that a track there needs, in square millimetres. The least if the via meets it on several layers.
    needed: f64,
}

impl Islands {
    fn of(copper: &Copper, net: &NetName) -> Self {
        let mut islands = Self::default();
        for (number, group) in copper.groups_apart(net, &is_via).into_iter().enumerate() {
            let shapes = group.shapes.into_iter().filter(|shape| !is_via(copper.shapes()[*shape].item));
            islands.shapes.extend(shapes.map(|shape| (shape, number)));
            islands.pieces.extend(group.pieces.into_iter().map(|piece| (piece, number)));
        }
        islands
    }

    fn joined_by(&self, via: &Via, ground: &Ground, demand: &Demand) -> BTreeMap<usize, Side> {
        let mut sides: BTreeMap<usize, Side> = BTreeMap::new();
        let ring = Patch::disc(via.at, via.diameter.nm() / 2);
        let Some(bounds) = ring.bounds() else { return sides };
        let (state, copper) = (ground.state, ground.copper);
        let near = copper.within(bounds).into_iter().filter_map(|shape| {
            let island = *self.shapes.get(&shape)?;
            let shape = &copper.shapes()[shape];
            shape.patches.iter().any(|patch| distance(patch, &ring) == 0.0).then_some((island, shape.layers))
        });
        let near: Vec<_> = near.collect();
        for layer in CopperLayer::stack(state.board.copper_layers).filter(|layer| state.has_ring(via, *layer)) {
            let shapes = near.iter().filter(|(_, layers)| layers.contains(Layer::Copper(layer)));
            let shapes = shapes.map(|(island, _)| (*island, false));
            let pieces = copper.pieces_touched(demand.net, layer, &ring).into_iter();
            let pieces = pieces.filter_map(|piece| Some((*self.pieces.get(&piece)?, true)));
            let needed = demand.section_on(layer);
            for (island, is_area) in shapes.chain(pieces) {
                let side = sides.entry(island).or_insert(Side { is_area, needed });
                (side.is_area, side.needed) = (side.is_area || is_area, side.needed.min(needed));
            }
        }
        sides
    }
}

fn is_via(item: BoardItem) -> bool {
    matches!(item, BoardItem::Via(_))
}
