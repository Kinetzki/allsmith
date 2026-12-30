//! Makes the edits that take components to their new places.

use std::{collections::BTreeSet, sync::Arc};

use allsmith_board_checker::overlapping;
use allsmith_electronics_model::{Angle, BoardEdit, LooseFootprint, Point, reading_order};
use allsmith_electronics_state::{BoardItem, BoardState, FootprintOwner, PlacedFootprint};

use crate::{
    Outcome, Remark,
    part::{Part, item, name},
};

/// Where a component is wanted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stand {
    pub at: Point,
    pub angle: Angle,
}

/// Locked components stay and are named, and so is what overlaps afterwards (A782).
pub fn moved<'a>(state: &BoardState, wanted: impl IntoIterator<Item = (Part<'a>, Stand)>) -> Outcome {
    let mut outcome = Outcome::default();
    let mut footprints = state.footprints.clone();
    let mut changed = Vec::new();
    for (part, Stand { at, angle }) in wanted {
        let placed = part.placed;
        if placed.is_locked {
            outcome.left_out.push(part.remark("is locked and stays where it is"));
            continue;
        }
        if placed.is_placed && (placed.at, placed.angle) == (at, angle) {
            continue;
        }
        outcome.done.push(BoardItem::Footprint(placed.owner));
        if !part.has_courtyard() {
            outcome.not_judged.push(part.remark("has no courtyard, so nothing says what it overlaps"));
        }
        let moved = Arc::new(PlacedFootprint { at, angle, is_placed: true, ..placed.clone() });
        if let Some(before) = footprints.iter_mut().find(|other| other.owner == placed.owner) {
            *before = Arc::clone(&moved);
        }
        changed.push(moved);
    }
    outcome.edits = edits(state, changed.iter().map(AsRef::as_ref));
    outcome.to_check = overlaps(&footprints, &outcome.done);
    outcome
}

/// Gives footprints the places that they have here, and their names as well.
pub fn edits<'a>(state: &BoardState, changed: impl Iterator<Item = &'a PlacedFootprint>) -> Vec<BoardEdit> {
    let mut edits = Vec::new();
    let mut loose = Vec::new();
    for placed in changed {
        let &PlacedFootprint { at, angle, reference_place: reference_text, value_place: value_text, .. } = placed;
        match placed.owner {
            FootprintOwner::Component(_) => {
                edits.extend(placed.placement().map(|placement| BoardEdit::Place { placement }));
            }
            FootprintOwner::Loose(id) => {
                let known = state.board.loose.iter().find(|loose| loose.id == id).map(AsRef::as_ref);
                loose.extend(known.map(|known: &LooseFootprint| LooseFootprint {
                    at,
                    angle,
                    reference_text,
                    value_text,
                    ..known.clone()
                }));
            }
        }
    }
    if !loose.is_empty() {
        let (areas, texts, drawings) = Default::default();
        edits.push(BoardEdit::Draw { areas, texts, drawings, loose });
    }
    edits
}

/// Of each pair at least one has moved, and that one comes first.
fn overlaps(footprints: &[Arc<PlacedFootprint>], moved: &[BoardItem]) -> Vec<Remark> {
    if moved.is_empty() {
        return Vec::new();
    }
    let moved: BTreeSet<_> = moved.iter().filter_map(|item| item.owner()).collect();
    let found = |owner| footprints.iter().find(|placed| placed.owner == owner);
    let pairs = overlapping(footprints).into_iter().filter(|pair| pair.iter().any(|owner| moved.contains(owner)));
    let mut pairs: Vec<_> = pairs.filter_map(|[one, other]| Some([found(one)?, found(other)?])).collect();
    for pair in &mut pairs {
        pair.sort_by_cached_key(|placed| (!moved.contains(&placed.owner), reading_order(&placed.reference)));
    }
    pairs.sort_by_cached_key(|pair| pair.map(|placed| reading_order(&placed.reference)));
    let remarks = pairs.into_iter().map(|[one, other]| Remark {
        items: vec![item(one.owner), item(other.owner)],
        what: format!("{} and {}", name(one), name(other)),
        reason: "overlap".into(),
    });
    remarks.collect()
}
