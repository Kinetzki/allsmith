use std::sync::Arc;

use allsmith_electronics_model::{Footprint, Length, Presence};
use allsmith_electronics_state::{FootprintOwner, PlacedFootprint};
use allsmith_stand_in::{Height, HeightOrigin, body};

use crate::{
    place::{Place, height_of},
    shapes::{Found, Shapes},
    simple::Simple,
    solid::Body,
};

/// What stands on a board for one component: its 3D shapes, or a simple body instead of them.
#[derive(Debug)]
pub struct ComponentSolid {
    pub owner: FootprintOwner,
    /// Set when a simple body stands in for the component.
    pub stand_in: Option<StandIn>,
    bodies: Vec<Body>,
    boxes: Vec<Body>,
    placed: Arc<PlacedFootprint>,
    thickness: Length,
    found: Found,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StandIn {
    pub reason: Reason,
    pub height: Height,
}

/// Why a component has no 3D shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reason {
    /// Its footprint names no 3D shape.
    NoShape,
    Loading,
    /// The shape cannot be used until the project is opened again.
    Unusable {
        file: String,
        reason: String,
    },
}

impl StandIn {
    /// Otherwise the height says little about the component (D47).
    pub fn is_height_known(&self) -> bool {
        self.height.origin == HeightOrigin::Entered
    }
}

/// Whether anything can stand on the board for this footprint.
pub(crate) fn stands_on_board(placed: &PlacedFootprint) -> bool {
    placed.is_placed && placed.is_fitted
}

impl ComponentSolid {
    /// `None` for what has no body, such as a component that is not fitted, a logo, a hole for a screw or a coil that
    /// is drawn in copper.
    pub(crate) fn new(
        placed: &Arc<PlacedFootprint>,
        thickness: Length,
        shapes: &Shapes,
        previous: Option<&Arc<Self>>,
    ) -> Option<Arc<Self>> {
        if !stands_on_board(placed) {
            return None;
        }
        let found = shapes.find(&placed.footprint.models);
        if let Some(same) = previous.filter(|previous| previous.is_made_from(placed, thickness, &found)) {
            return Some(same.clone());
        }
        let place = Place::on_board(placed.at, placed.angle, placed.side, thickness);
        let made_up = |reason| made_up(&placed.footprint, reason, place, shapes);
        let (stand_in, bodies, boxes) = match &found {
            Found::Nothing if !is_component(placed.presence, &placed.footprint) => return None,
            Found::Nothing => made_up(Reason::NoShape)?,
            Found::Loading => made_up(Reason::Loading)?,
            Found::Unusable { file, reason } => {
                made_up(Reason::Unusable { file: file.clone(), reason: reason.clone() })?
            }
            Found::Loaded(loaded) => {
                let models = &placed.footprint.models;
                let places = loaded.iter().map(|(index, shape)| (shape, place.of_shape(&models[*index])));
                let bodies = places.clone().map(|(shape, place)| Body::new(shape.solid.clone(), place));
                let boxes = places.map(|(shape, place)| Body::new(shape.around.clone(), place.moved(shape.middle)));
                (None, bodies.collect(), boxes.collect())
            }
        };
        Some(Arc::new(Self { owner: placed.owner, stand_in, bodies, boxes, placed: placed.clone(), thickness, found }))
    }

    /// The footprint that it is made from.
    pub fn placed(&self) -> &PlacedFootprint {
        &self.placed
    }

    /// Its 3D shapes, or the simple body that stands in for them.
    pub fn bodies(&self) -> &[Body] {
        &self.bodies
    }

    /// How far its 3D shapes stand out from the board. None while a simple body stands in for them.
    pub fn height_of_shapes(&self) -> Option<Length> {
        let Found::Loaded(loaded) = &self.found else { return None };
        let models = &self.placed.footprint.models;
        loaded.iter().map(|(index, shape)| height_of(&models[*index], shape.solid.shape.mesh())).max()
    }

    /// For sheets, which show only boxes (A140): one around each 3D shape, or the simple body without pins and feet.
    pub fn boxes(&self) -> &[Body] {
        &self.boxes
    }

    fn is_made_from(&self, placed: &Arc<PlacedFootprint>, thickness: Length, found: &Found) -> bool {
        let is_same = Arc::ptr_eq(&self.placed, placed) || self.placed == *placed;
        is_same && self.thickness == thickness && self.found.is_same(found)
    }
}

/// Without a 3D shape, a footprint can also be a hole for a screw, a logo or a mark for the assembly machine. Whoever
/// enters a height decides it.
fn is_component(presence: Presence, footprint: &Footprint) -> bool {
    presence.in_bill || presence.in_placement || footprint.height.is_some()
}

/// Whether a simple body stands in for a component with this footprint while no 3D shape can be used.
pub fn has_simple_body(footprint: &Footprint) -> bool {
    let is_component = !footprint.models.is_empty() || is_component(footprint.presence, footprint);
    is_component && body(footprint).is_some()
}

/// The simple body with and without what is only seen. `None` for what has no body, unless a 3D shape will come.
fn made_up(
    footprint: &Footprint,
    reason: Reason,
    place: Place,
    shapes: &Shapes,
) -> Option<(Option<StandIn>, Vec<Body>, Vec<Body>)> {
    let Some(body) = body(footprint) else {
        let height = Height { length: footprint.height?, origin: HeightOrigin::Entered };
        return (reason == Reason::Loading).then(|| (Some(StandIn { reason, height }), Vec::new(), Vec::new()));
    };
    let height = body.height;
    let Simple { dressed, block } = shapes.simple(body);
    Some((Some(StandIn { reason, height }), vec![Body::new(dressed, place)], vec![Body::new(block, place)]))
}
