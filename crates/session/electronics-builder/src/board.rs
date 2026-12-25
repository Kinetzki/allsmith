use std::sync::Arc;

use allsmith_copper_geometry::Copper;
use allsmith_doc_model::Project;
use allsmith_electronics_model::{Angle, AreaKind, Board, Component, Footprint, Layer, LooseFootprint, Point, Side};
use allsmith_electronics_state::{BoardState, CircuitState, FilledArea, FootprintOwner, PlacedFootprint};

use crate::{
    BoardVersion,
    accepted::annotate_board,
    beside::lay_beside,
    outline::{Curves, Drawn, Edge, edge},
};

/// What is quick to work out about a board.
pub struct Fresh {
    pub state: BoardState,
    /// With the areas of `state`.
    pub copper: Copper,
    pub edge: Curves,
}

/// Areas and problems come from `before`, an earlier version of the board, and `drawn` from the sketch that it follows.
pub fn fresh(
    project: &Project,
    board: &Arc<Board>,
    drawn: Option<&Drawn>,
    circuit: Option<&CircuitState>,
    before: Option<&BoardVersion>,
) -> Fresh {
    let mut footprints: Vec<PlacedFootprint> = Vec::new();
    if let Some(state) = circuit {
        for component in &state.circuit.components {
            if let Some(footprint) = footprint_of(project, component) {
                footprints.push(of_component(state, board, component, footprint));
            }
        }
    }
    for loose in &board.loose {
        if let Ok(footprint) = project.catalog().footprint(loose.footprint) {
            footprints.push(without_component(board, loose, footprint));
        }
    }
    let Edge { outline, curves } = edge(&board.outline, drawn, &footprints);
    lay_beside(&outline, &mut footprints);
    let footprints: Vec<_> = footprints.into_iter().map(Arc::new).collect();
    let shown = before.map(|before| before.state());
    let areas: Vec<_> = shown.into_iter().flat_map(|shown| &shown.areas).filter_map(|old| kept(board, old)).collect();
    let mut copper = Copper::new(board, &footprints);
    if let Some(earlier) = before.and_then(|before| before.kept_copper()) {
        copper = copper.with_areas_of(&earlier);
    }
    let copper = copper.with_areas(&areas);
    let mut state = BoardState {
        board: Arc::clone(board),
        open_connections: copper.open_connections(),
        outline,
        footprints,
        areas,
        bare_vias: copper.bare_vias().clone(),
        problems: shown.map(|shown| shown.problems.clone()).unwrap_or_default(),
        is_settled: false,
    };
    annotate_board(&mut state);
    Fresh { state, copper, edge: curves }
}

/// The copper of an area until its new one is there. `None` when the area does not lie there any more.
fn kept(board: &Board, old: &Arc<FilledArea>) -> Option<Arc<FilledArea>> {
    let area = board.areas.iter().find(|area| area.id == old.area && area.layers.contains(Layer::Copper(old.layer)))?;
    let AreaKind::Copper { net, .. } = &area.kind else { return None };
    let is_same = *net == old.net;
    Some(if is_same { Arc::clone(old) } else { Arc::new(FilledArea { net: net.clone(), ..FilledArea::clone(old) }) })
}

/// Whether a state that was made for this circuit still fits. Footprints can also come and go on their own.
pub fn is_current(state: &BoardState, project: &Project, board: &Arc<Board>, circuit: Option<&CircuitState>) -> bool {
    let components = circuit.into_iter().flat_map(|state| &state.circuit.components);
    let loose = board.loose.iter().filter_map(|loose| project.catalog().footprint(loose.footprint).ok());
    let footprints = components.filter_map(|component| footprint_of(project, component)).chain(loose);
    Arc::ptr_eq(&state.board, board)
        && footprints.map(Arc::as_ptr).eq(state.footprints.iter().map(|placed| Arc::as_ptr(&placed.footprint)))
}

fn footprint_of<'a>(project: &'a Project, component: &Component) -> Option<&'a Arc<Footprint>> {
    let id = component.footprint.filter(|_| component.presence.on_board)?;
    project.catalog().footprint(id).ok()
}

fn of_component(
    circuit: &CircuitState,
    board: &Board,
    component: &Component,
    footprint: &Arc<Footprint>,
) -> PlacedFootprint {
    let net = |number: &str| Some(circuit.netlist.net_at(component.id, number)?.name.clone());
    let placement = board.placement(component.id);
    let (at, angle, side) = placement.map_or(NOWHERE, |place| (place.at, place.angle, place.side));
    PlacedFootprint {
        owner: FootprintOwner::Component(component.id),
        reference: component.reference.clone(),
        value: component.value.clone(),
        footprint: Arc::clone(footprint),
        at,
        angle,
        side,
        is_placed: placement.is_some(),
        is_locked: placement.is_some_and(|place| place.locked),
        is_fitted: component.fitted,
        presence: component.presence,
        reference_place: placement.and_then(|place| place.reference_text),
        value_place: placement.and_then(|place| place.value_text),
        nets: footprint.pads.iter().map(|pad| net(&pad.number)).collect(),
        copper_layers: board.copper_layers,
    }
}

const NOWHERE: (Point, Angle, Side) = (Point::ORIGIN, Angle::ZERO, Side::Front);

fn without_component(board: &Board, loose: &LooseFootprint, footprint: &Arc<Footprint>) -> PlacedFootprint {
    PlacedFootprint {
        owner: FootprintOwner::Loose(loose.id),
        reference: loose.reference.clone(),
        value: loose.value.clone(),
        footprint: Arc::clone(footprint),
        at: loose.at,
        angle: loose.angle,
        side: loose.side,
        is_placed: true,
        is_locked: loose.locked,
        is_fitted: loose.fitted,
        presence: loose.presence,
        reference_place: loose.reference_text,
        value_place: loose.value_text,
        nets: footprint.pads.iter().map(|pad| loose.pads.get(&pad.number).cloned()).collect(),
        copper_layers: board.copper_layers,
    }
}
