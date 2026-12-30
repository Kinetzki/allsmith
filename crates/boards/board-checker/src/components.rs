//! Components that take each other's room.

use std::{collections::BTreeSet, sync::Arc};

use allsmith_copper_geometry::Hole;
use allsmith_electronics_model::{Bounds, Layer, Side};
use allsmith_electronics_state::{BoardItem, BoardRule, FootprintOwner, PlacedFootprint};

use crate::{
    courtyard::{Courtyard, SHRINK, courtyards, overlaps},
    findings::{Finding, Findings, MOST_COUNTED},
    ground::Ground,
    off_limits::OffLimits,
};

/// Of all round holes for pins in KiCad's library. Narrower ones are vias that a footprint brings along, such as those
/// that lead heat away from a chip (A279).
const NARROWEST_FOR_PINS: i64 = 400_000;

/// Those whose courtyards overlap, each with the smaller id first.
type Overlapping = BTreeSet<[FootprintOwner; 2]>;

/// The hole of one component that comes out under another one.
struct Covered<'g> {
    rule: BoardRule,
    hole: &'g Hole,
    owner: FootprintOwner,
    side: Side,
}

/// Those that have no courtyard, or one that makes no sense, are in no pair.
pub fn overlapping(footprints: &[Arc<PlacedFootprint>]) -> BTreeSet<[FootprintOwner; 2]> {
    let courtyards = courtyards(footprints);
    let sound: Vec<&Courtyard> = courtyards.iter().flatten().collect();
    overlaps(&sound).map(|(own, other, _)| pair(own.owner, other.owner)).collect()
}

pub fn check(ground: &Ground, findings: &mut Findings) {
    let mut courtyards: Vec<&Courtyard> = Vec::new();
    for courtyard in ground.courtyards() {
        match courtyard {
            Ok(courtyard) => courtyards.push(courtyard),
            Err(malformed) => findings.add(BoardRule::MalformedCourtyard, || Finding {
                items: vec![BoardItem::Footprint(malformed.owner)],
                at: malformed.at,
                layer: Some(Layer::Courtyard(malformed.side)),
                sizes: None,
                text: format!("the courtyard of {} {}", ground.component(malformed.owner), malformed.reason),
            }),
        }
    }
    let overlapping = check_courtyards(ground, &courtyards, findings);
    check_holes(ground, &courtyards, &overlapping, findings);
}

fn check_courtyards(ground: &Ground, courtyards: &[&Courtyard], findings: &mut Findings) -> Overlapping {
    let mut overlapping = Overlapping::new();
    let mut count = 0;
    for (own, other, at) in overlaps(courtyards).take(MOST_COUNTED) {
        findings.add(BoardRule::CourtyardsOverlap, || Finding {
            items: vec![BoardItem::Footprint(own.owner), BoardItem::Footprint(other.owner)],
            at,
            layer: Some(Layer::Courtyard(own.side)),
            sizes: None,
            text: format!("{} and {} overlap", ground.component(own.owner), ground.component(other.owner)),
        });
        overlapping.insert(pair(own.owner, other.owner));
        count += 1;
    }
    if count == MOST_COUNTED {
        findings.cut_short(BoardRule::CourtyardsOverlap);
    }
    overlapping
}

/// Pins and screws go through the board, so they need their place on both sides (A279).
fn check_holes(ground: &Ground, courtyards: &[&Courtyard], overlapping: &Overlapping, findings: &mut Findings) {
    let mut count = 0;
    for own in courtyards.chunk_by(|one, next| one.owner == next.owner) {
        let component = own[0].owner;
        let mut covered = holes_covered(ground, component, own, overlapping);
        covered.sort_by_key(|one| one.rule);
        for alike in covered.chunk_by(|one, next| (one.rule, one.owner) == (next.rule, next.owner)) {
            findings.add(alike[0].rule, || under_component(ground, component, alike));
            count += 1;
            if count == MOST_COUNTED {
                findings.cut_short(BoardRule::PthInsideCourtyard);
                findings.cut_short(BoardRule::NpthInsideCourtyard);
                return;
            }
        }
    }
}

/// All holes in the courtyards of this component that belong to others, in the order of the board. Those of components
/// that overlap with it anyway are left out.
fn holes_covered<'g>(
    ground: &'g Ground,
    component: FootprintOwner,
    own: &[&Courtyard],
    overlapping: &Overlapping,
) -> Vec<Covered<'g>> {
    let Some(bounds) = own.iter().map(|courtyard| courtyard.bounds).reduce(Bounds::and) else { return Vec::new() };
    let foreign = ground.copper.holes_near(bounds).filter_map(|hole| {
        let owner = hole.item.owner().filter(|owner| *owner != component)?;
        let counts = is_for_a_pin(hole) && ground.is_on_board(hole.item);
        (counts && !overlapping.contains(&pair(owner, component))).then_some((hole, owner))
    });
    let mut foreign = foreign.peekable();
    if foreign.peek().is_none() {
        return Vec::new();
    }
    let rooms: Vec<(Side, OffLimits)> =
        own.iter().filter_map(|courtyard| Some((courtyard.side, courtyard.room()?))).collect();
    let covered = foreign.filter_map(|(hole, owner)| {
        let (side, _) = rooms.iter().find(|(_, room)| room.is_too_near(&hole.patch, -SHRINK as i64))?;
        let rule = if hole.is_plated { BoardRule::PthInsideCourtyard } else { BoardRule::NpthInsideCourtyard };
        Some(Covered { rule, hole, owner, side: *side })
    });
    covered.collect()
}

fn under_component(ground: &Ground, component: FootprintOwner, alike: &[Covered]) -> Finding {
    let Covered { hole, side, .. } = &alike[0];
    let lies = match alike.len() - 1 {
        0 => "lies".to_owned(),
        more => format!("and {more} more of its holes lie"),
    };
    Finding {
        items: vec![hole.item, BoardItem::Footprint(component)],
        at: hole.patch.bounds().map(|bounds| bounds.center()).unwrap_or_default(),
        layer: Some(Layer::Courtyard(*side)),
        sizes: None,
        text: format!(
            "{} {lies} under {}",
            ground.name_of_hole(hole.item, hole.net.as_ref()),
            ground.component(component)
        ),
    }
}

fn is_for_a_pin(hole: &Hole) -> bool {
    !hole.is_plated || hole.is_slot() || 2 * hole.patch.radius >= NARROWEST_FOR_PINS
}

fn pair(one: FootprintOwner, other: FootprintOwner) -> [FootprintOwner; 2] {
    [one.min(other), one.max(other)]
}
