use std::{collections::BTreeSet, sync::Arc};

use allsmith_electronics_model::{Angle, Bounds, Circuit, ComponentId, Placement, Point};
use allsmith_electronics_state::{BoardState, FootprintOwner, Outline, PlacedFootprint};

use crate::{
    arrange::{Task, arrange, arrange_in_a_square},
    free::on_grid,
    layout::Layout,
    parts::by_reference,
    rooms::breaks_the_outline,
};

#[derive(Debug, Clone, PartialEq)]
pub struct Suggestion {
    /// For every chosen component that found room, with its lock and the places of its texts as they were.
    pub placements: Vec<Placement>,
    /// Those for which there is no room. They stay where they are.
    pub without_room: Vec<ComponentId>,
}

/// All components without a place when `chosen` is None. Chosen ones that have a place already are placed anew, unless
/// they are locked.
///
/// The circuit tells which chip a capacitor between two supplies belongs to: the one that is drawn next to it. Without
/// it such capacitors are dealt out to the chips in turn.
///
/// A component whose footprint has edge lines that are not closed (A177) counts as one without room, because the
/// board would lose its outline.
pub fn suggest(state: &BoardState, circuit: Option<&Circuit>, chosen: Option<&BTreeSet<ComponentId>>) -> Suggestion {
    let is_chosen = |placed: &PlacedFootprint| match placed.owner {
        FootprintOwner::Component(_) if placed.is_locked || !placed.presence.on_board => false,
        FootprintOwner::Component(id) => chosen.map_or(!placed.is_placed, |chosen| chosen.contains(&id)),
        FootprintOwner::Loose(_) => false,
    };
    let (moving, others): (Vec<_>, Vec<_>) = state.footprints.iter().cloned().partition(|placed| is_chosen(placed));
    let (hopeless, moving): (Vec<_>, Vec<_>) =
        moving.into_iter().partition(|placed| breaks_the_outline(&placed.footprint));
    let staying: Vec<&PlacedFootprint> = others.iter().map(Arc::as_ref).filter(|placed| placed.is_placed).collect();
    let mut without_room = hopeless;
    let mut placements = Vec::new();
    if !moving.is_empty() {
        let task = Task { board: &state.board, moving: &moving, staying: &staying, circuit };
        let layout = match &state.outline {
            Outline::Closed { edge, cutouts } => arrange(task, edge.clone(), cutouts),
            Outline::Missing { .. } => arrange_in_a_square(task),
        };
        let is_free = matches!(state.outline, Outline::Missing { .. }) && staying.is_empty();
        let shift = if is_free { to_the_origin(&layout) } else { Point::ORIGIN };
        for ((part, place), is_settled) in layout.parts.iter().zip(&layout.places).zip(&layout.is_settled) {
            if *is_settled {
                placements.extend(placement(&part.placed, place.at + shift, place.turn));
            } else {
                without_room.push(part.placed.clone());
            }
        }
    }
    without_room.sort_by_cached_key(|placed| by_reference(placed));
    Suggestion { placements, without_room: without_room.iter().filter_map(|placed| component(placed)).collect() }
}

fn component(placed: &PlacedFootprint) -> Option<ComponentId> {
    match placed.owner {
        FootprintOwner::Component(id) => Some(id),
        FootprintOwner::Loose(_) => None,
    }
}

fn placement(placed: &PlacedFootprint, at: Point, turn: usize) -> Option<Placement> {
    Some(Placement {
        component: component(placed)?,
        at,
        angle: Angle::from_degrees(90 * turn as i32),
        side: placed.side,
        locked: placed.is_locked,
        reference_text: placed.reference_place,
        value_text: placed.value_place,
    })
}

/// Puts the middle of a block that nothing holds in its place there.
fn to_the_origin(layout: &Layout) -> Point {
    let settled = (0..layout.parts.len()).filter(|part| layout.is_settled[*part]);
    let areas = settled.map(|part| layout.area(part, layout.places[part]));
    areas.reduce(Bounds::and).map_or(Point::ORIGIN, |block| on_grid(-block.center()))
}
