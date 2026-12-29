//! Copper that comes too near to other copper or to a hole, counted as in KiCad.

use std::slice;

use allsmith_copper_geometry::{CopperShape, Hole, distance};
use allsmith_electronics_model::{Bounds, CopperLayer, Layer, LayerSet, NetName, PadKind, Patch, Point};
use allsmith_electronics_state::{BoardItem, BoardRule};

use crate::{
    findings::{Finding, sizes},
    ground::{Ground, SNAP, TOLERANCE, can_have_net, is_pad},
    lines::meeting,
    names::{about, mm},
    nearest::Nearest,
};

#[derive(Debug, Clone, Copy)]
pub struct Clash<'a> {
    pub rule: BoardRule,
    copper: &'a CopperShape,
    other: Other<'a>,
    layer: CopperLayer,
    /// From surface to surface in nanometres, zero when they touch.
    pub gap: f64,
    needed: i64,
}

#[derive(Debug, Clone, Copy)]
enum Other<'a> {
    Copper(&'a CopperShape),
    Hole(&'a Hole),
}

impl<'a> Clash<'a> {
    pub fn of_copper(ground: &Ground, copper: &'a CopperShape, other: &'a CopperShape) -> Option<Self> {
        let needed = ground.copper.needed(copper.clearance, other.clearance);
        Self::nearer_than(needed, shared_layer(copper.layers, other.layers)?, ground, copper, other)
    }

    /// The same, whatever distance the board itself asks for.
    pub fn nearer_than(
        needed: i64,
        layer: CopperLayer,
        ground: &Ground,
        copper: &'a CopperShape,
        other: &'a CopperShape,
    ) -> Option<Self> {
        if copper.item == other.item
            || !are_near(copper.bounds, other.bounds, needed)
            || are_one_net((copper.item, &copper.net), (other.item, &other.net))
        {
            return None;
        }
        let (gap, _) = closest(&copper.patches, &other.patches)?;
        if !is_broken(gap, needed)
            || !ground.is_on_board(other.item)
            || are_joined_on_purpose(ground, copper, other)
            || is_let_in(ground, copper, other, layer)
            || is_let_in(ground, other, copper, layer)
        {
            return None;
        }
        let rule = match gap > 0.0 {
            true => BoardRule::Clearance,
            false if do_cross(copper, other) => BoardRule::TracksCrossing,
            false if do_join_nets(copper, other) => BoardRule::ShortingItems,
            false => BoardRule::Clearance,
        };
        Some(Self { rule, copper, other: Other::Copper(other), layer, gap, needed })
    }

    pub fn of_hole(ground: &Ground, copper: &'a CopperShape, hole: &'a Hole) -> Option<Self> {
        let ((rule, needed), bounds) = (asked_by_hole(ground, copper, hole), hole.patch.bounds()?);
        if copper.item == hole.item || !are_near(copper.bounds, bounds, needed) || is_own_hole(copper, hole) {
            return None;
        }
        let (gap, _) = closest(&copper.patches, slice::from_ref(&hole.patch))?;
        let layer = shared_layer(copper.layers, hole.layers)?;
        // What a footprint draws may cover the holes of the pads that it joins, but another of its pads may not.
        let may_be_joined = hole.net.is_some() && !(is_pad(copper.item) && copper.item.owner() == hole.item.owner());
        if !is_broken(gap, needed)
            || !ground.is_on_board(hole.item)
            || are_one_pad(ground, copper.item, hole.item)
            || may_be_joined && is_on_tie_pad(ground, bounds.center(), hole.net.as_ref(), copper.item, layer)
        {
            return None;
        }
        // Where a via has no ring, its wall is the copper that everything else has to stay away from.
        let as_copper = ground.copper.needed(copper.clearance, hole.clearance);
        let (rule, needed, layer) = match shared_layer(copper.layers, ground.copper.bare_layers(hole.item)) {
            Some(layer) if gap == 0.0 && can_have_net(copper.item) => (BoardRule::ShortingItems, as_copper, layer),
            Some(layer) if is_broken(gap, as_copper) => (BoardRule::Clearance, as_copper, layer),
            _ => (rule, needed, layer),
        };
        Some(Self { rule, copper, other: Other::Hole(hole), layer, gap, needed })
    }

    pub fn items(&self) -> [BoardItem; 2] {
        [self.copper.item, self.other.item()]
    }

    /// Copper that is too near to copper says more than copper that is too near to a hole in it.
    pub fn is_worse_than(&self, other: &Self) -> bool {
        let rank = |clash: &Self| u8::from(matches!(clash.other, Other::Hole(_)));
        rank(self).cmp(&rank(other)).then(self.gap.total_cmp(&other.gap)).is_lt()
    }

    pub fn finding(&self, ground: &Ground) -> Finding {
        let nearest = closest(&self.copper.patches, self.other.patches());
        let nearest = nearest.and_then(|(_, [own, other])| Nearest::between(own, other));
        let sizes = sizes(self.gap, self.needed);
        let copper = ground.name_of_copper(self.copper.item, self.copper.net.as_ref());
        let (touches, other) = match self.other {
            Other::Copper(other) if self.rule == BoardRule::TracksCrossing => {
                ("crosses", ground.name_of_copper(other.item, other.net.as_ref()))
            }
            Other::Copper(other) => ("touches", ground.name_of_copper(other.item, other.net.as_ref())),
            Other::Hole(hole) => ("runs into", ground.name_of_hole(hole.item, hole.net.as_ref())),
        };
        let text = if self.gap > 0.0 {
            let (measured, needed) = (about(sizes.measured), mm(sizes.needed));
            format!("{copper} is {measured} away from {other}, but {needed} are needed")
        } else {
            format!("{copper} {touches} {other}")
        };
        Finding {
            items: self.items().to_vec(),
            at: nearest.map_or(self.copper.bounds.center(), Nearest::middle),
            layer: Some(Layer::Copper(self.layer)),
            sizes: Some(sizes),
            text,
        }
    }
}

impl<'a> Other<'a> {
    fn item(self) -> BoardItem {
        match self {
            Self::Copper(copper) => copper.item,
            Self::Hole(hole) => hole.item,
        }
    }

    fn patches(self) -> &'a [Patch] {
        match self {
            Self::Copper(copper) => &copper.patches,
            Self::Hole(hole) => slice::from_ref(&hole.patch),
        }
    }
}

/// How far the copper has to stay away, and the rule that asks for the most.
fn asked_by_hole(ground: &Ground, copper: &CopperShape, hole: &Hole) -> (BoardRule, i64) {
    let needed = ground.copper.needed_to_hole(copper.clearance, hole);
    if hole.is_plated || !hole.is_slot() {
        return (BoardRule::HoleClearance, needed);
    }
    // A milled slot counts as a part of the board's edge, where contacts belong.
    let own = copper.clearance.own.max(hole.clearance.own).unwrap_or(0);
    let as_hole = own.max(ground.minimum().copper_to_hole.nm());
    match needed > as_hole && !ground.is_contact(copper.item) {
        true => (BoardRule::CopperEdgeClearance, needed),
        false => (BoardRule::HoleClearance, as_hole),
    }
}

/// Much cheaper than measuring, which matters when a few nets have to stay far away from everything.
fn are_near(a: Bounds, b: Bounds, needed: i64) -> bool {
    a.grown(needed + SNAP).overlaps(&b)
}

/// Copper that touches is wrong even where no distance is asked for.
fn is_broken(gap: f64, needed: i64) -> bool {
    gap == 0.0 || needed as f64 - gap > TOLERANCE as f64
}

pub fn shared_layer(a: LayerSet, b: LayerSet) -> Option<CopperLayer> {
    a.iter().filter(|layer| b.contains(*layer)).find_map(Layer::copper)
}

fn closest<'p>(a: &'p [Patch], b: &'p [Patch]) -> Option<(f64, [&'p Patch; 2])> {
    let pairs = a.iter().flat_map(|one| b.iter().map(move |other| (distance(one, other), [one, other])));
    pairs.min_by(|(a, _), (b, _)| a.total_cmp(b))
}

/// KiCad does not compare things with each other that never have a net, such as texts. A pad without a net keeps its
/// distance to other pads and drawings without one, while a track or via may still lead to it.
pub fn are_one_net((a, of_a): (BoardItem, &Option<NetName>), (b, of_b): (BoardItem, &Option<NetName>)) -> bool {
    match (can_have_net(a), can_have_net(b)) {
        (true, true) => of_a == of_b && (of_a.is_some() || is_routed(a) || is_routed(b) || !is_pad(a) && !is_pad(b)),
        (false, false) => true,
        _ => false,
    }
}

/// The same for a hole. Without a net, one that is not plated belongs to nothing, and nothing belongs to a pad.
fn is_own_hole(copper: &CopperShape, hole: &Hole) -> bool {
    are_one_net((copper.item, &copper.net), (hole.item, &hole.net))
        && (copper.net.is_some() || hole.is_plated && !is_pad(copper.item))
}

fn is_routed(item: BoardItem) -> bool {
    matches!(item, BoardItem::Track(_) | BoardItem::Via(_))
}

/// Copper without a net counts here as well, except between pads.
fn do_join_nets(a: &CopperShape, b: &CopperShape) -> bool {
    let are_pads = is_pad(a.item) && is_pad(b.item);
    can_have_net(a.item) && can_have_net(b.item) && (!are_pads || a.net.is_some() && b.net.is_some())
}

fn do_cross(a: &CopperShape, b: &CopperShape) -> bool {
    let line = |shape: &CopperShape| match (shape.item, shape.patches.first().map(|patch| &*patch.core)) {
        (BoardItem::Track(_), Some([from, to])) => Some([*from, *to]),
        _ => None,
    };
    line(a).zip(line(b)).is_some_and(|(a, b)| meeting(a, b).is_some())
}

/// By their footprint (A176).
fn are_joined_on_purpose(ground: &Ground, a: &CopperShape, b: &CopperShape) -> bool {
    let is_within_footprint = a.item.owner().is_some() && a.item.owner() == b.item.owner();
    let leads_to = |tied: &CopperShape, other: &CopperShape| {
        other.net.as_ref().is_some_and(|net| tied.tied.contains(net))
            && (is_within_footprint || can_have_net(tied.item) != can_have_net(other.item))
    };
    are_one_pad(ground, a.item, b.item) || are_in_one_tie(ground, a.item, b.item) || leads_to(a, b) || leads_to(b, a)
}

fn are_one_pad(ground: &Ground, a: BoardItem, b: BoardItem) -> bool {
    let (one, other) = (ground.pad(a), ground.pad(b));
    let is_same = one.zip(other).is_some_and(|(a, b)| !a.number.is_empty() && a.number == b.number);
    is_same && a.owner() == b.owner()
}

fn are_in_one_tie(ground: &Ground, a: BoardItem, b: BoardItem) -> bool {
    let footprint = a.owner().filter(|own| Some(*own) == b.owner()).and_then(|owner| ground.footprint(owner));
    let Some(((footprint, a), b)) = footprint.zip(ground.pad(a)).zip(ground.pad(b)) else { return false };
    footprint.footprint.net_ties.iter().any(|group| group.contains(&a.number) && group.contains(&b.number))
}

/// Copper may enter a pad of its own net that another footprint joins with others, however near these are.
fn is_let_in(ground: &Ground, copper: &CopperShape, other: &CopperShape, layer: CopperLayer) -> bool {
    if copper.item.owner() == other.item.owner() {
        return false;
    }
    let has_ties = other.item.owner().and_then(|owner| ground.footprint(owner));
    if has_ties.is_none_or(|footprint| footprint.footprint.net_ties.is_empty()) || !can_have_net(copper.item) {
        return false;
    }
    let nearest = closest(&copper.patches, &other.patches);
    nearest
        .and_then(|(_, [own, other])| Nearest::between(own, other))
        .is_some_and(|nearest| is_on_tie_pad(ground, nearest.own, copper.net.as_ref(), other.item, layer))
}

/// Whether the point lies on a pad of this net that the footprint of `item` joins with others.
fn is_on_tie_pad(ground: &Ground, at: Point, net: Option<&NetName>, item: BoardItem, layer: CopperLayer) -> bool {
    let Some(footprint) = item.owner().and_then(|owner| ground.footprint(owner)) else { return false };
    let ties = &footprint.footprint.net_ties;
    if ties.is_empty() {
        return false;
    }
    let dot = Patch::disc(at, TOLERANCE);
    footprint
        .pads()
        .filter(|pad| pad.net == net && ties.iter().any(|group| group.contains(&pad.pad.number)))
        .filter(|pad| pad.layers.contains(Layer::Copper(layer)) || pad.pad.kind == PadKind::Through)
        .any(|pad| pad.copper.iter().any(|patch| distance(patch, &dot) == 0.0))
}
