//! Copper and components at the edge of the board and at its cutouts.

use std::{collections::HashSet, slice};

use allsmith_copper_geometry::CopperShape;
use allsmith_electronics_model::{BoardOutline, Layer, Patch, Point};
use allsmith_electronics_state::{BoardItem, BoardRule, Outline};

use crate::{
    findings::{Finding, Findings, sizes},
    ground::{Ground, is_pad, owner},
    names::{about, mm},
    off_limits::OffLimits,
};

pub fn check(ground: &Ground, findings: &mut Findings) {
    if let Outline::Missing { reason } = &ground.state.outline {
        findings.add(BoardRule::InvalidOutline, || no_outline(ground, reason));
    }
    let Some(outside) = outside(ground) else { return };
    let beside = check_components(ground, &outside, findings);
    for shapes in ground.copper.shapes().chunk_by(|a, b| a.item == b.item) {
        let item = shapes[0].item;
        if is_too_near(ground, &outside, shapes) && ground.is_on_board(item) && !beside.contains(&item) {
            findings.add(BoardRule::CopperEdgeClearance, || finding(ground, &outside, shapes));
        }
    }
}

/// None for a board without an outline.
pub fn outside(ground: &Ground) -> Option<OffLimits> {
    match &ground.state.outline {
        Outline::Closed { edge, cutouts } => OffLimits::outside(edge, cutouts),
        Outline::Missing { .. } => None,
    }
}

/// `shapes` is the copper of one item.
pub fn is_too_near(ground: &Ground, outside: &OffLimits, shapes: &[CopperShape]) -> bool {
    let needed = ground.minimum().copper_to_edge.nm();
    let mut patches = shapes.iter().flat_map(|shape| &shape.patches);
    patches.any(|patch| outside.is_too_near(patch, needed)) && !ground.is_contact(shapes[0].item)
}

pub fn finding(ground: &Ground, outside: &OffLimits, shapes: &[CopperShape]) -> Finding {
    let first = &shapes[0];
    let places =
        shapes.iter().flat_map(|shape| shape.patches.iter().map(move |patch| (shape, outside.distance(patch))));
    let places = places.filter_map(|(shape, place)| place.map(|(gap, at)| (shape, gap, at)));
    let nearest = places.min_by(|(_, a, _), (_, b, _)| a.total_cmp(b));
    let (shape, gap, at) = nearest.unwrap_or((first, 0.0, first.bounds.center()));
    let name = ground.name_of_copper(shape.item, shape.net.as_ref());
    let sizes = sizes(gap, ground.minimum().copper_to_edge.nm());
    let text = if gap > 0.0 {
        let (measured, needed) = (about(sizes.measured), mm(sizes.needed));
        format!("{name} is {measured} away from the edge of the board, but {needed} are needed")
    } else {
        format!("{name} reaches over the edge of the board")
    };
    Finding { items: vec![shape.item], at, layer: shape.layers.iter().next(), sizes: Some(sizes), text }
}

/// One problem for each component with a pad or hole that is not completely on the board. Gives back these pads.
fn check_components(ground: &Ground, outside: &OffLimits, findings: &mut Findings) -> HashSet<BoardItem> {
    let of_copper = ground.shapes().map(|shape| (shape.item, &*shape.patches));
    let of_holes = ground.holes().map(|hole| (hole.item, slice::from_ref(&hole.patch)));
    let (mut pads, mut components) = (HashSet::new(), HashSet::new());
    for (item, patches) in of_copper.chain(of_holes).filter(|(item, _)| is_pad(*item)) {
        let Some(patch) = patches.iter().find(|patch| outside.is_too_near(patch, 0)) else { continue };
        if ground.is_contact(item) && patches.iter().any(|patch| outside.is_crossed_by(patch)) {
            continue;
        }
        pads.insert(item);
        if let Some(owner) = owner(item).filter(|owner| components.insert(*owner)) {
            findings.add(BoardRule::OutsideBoard, || Finding {
                items: vec![BoardItem::Footprint(owner)],
                at: place(outside, patch),
                layer: None,
                sizes: None,
                text: format!("{} sticks out of the board", ground.component(owner)),
            });
        }
    }
    pads
}

fn place(outside: &OffLimits, patch: &Patch) -> Point {
    outside.distance(patch).map(|(_, at)| at).unwrap_or_default()
}

fn no_outline(ground: &Ground, reason: &str) -> Finding {
    let start = match &ground.state.board.outline {
        BoardOutline::Own { shapes } => shapes.first().and_then(|shape| shape.path().first().copied()),
        BoardOutline::None | BoardOutline::Sketch { .. } => None,
    };
    Finding {
        items: Vec::new(),
        at: start.unwrap_or_default(),
        layer: Some(Layer::Edge),
        sizes: None,
        text: format!("the board has no valid outline: {reason}"),
    }
}
