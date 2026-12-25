use std::sync::Arc;

use allsmith_electronics_model::{Bounds, Footprint, Layer, Length, Pad, Patch, Point, Shape, Side};
use allsmith_electronics_state::{FootprintOwner, PlacedFootprint};

use crate::{
    place::Place,
    shapes::{Found, Shapes},
    solid::Body,
};

/// Of a component that has none (A137).
const USUAL_HEIGHT: Length = Length::from_um(1_000);
/// In nanometres. What has less width, depth or height than this is a line or a print and not the body of a component.
const SMALLEST: i64 = 10_000;
/// For a component of which nothing at all is drawn.
const DOT: Bounds = Bounds { min: Point::um(-500, -500), max: Point::um(500, 500) };

/// What stands on a board for one component: its 3D shapes, or a box instead of them.
#[derive(Debug)]
pub struct ComponentSolid {
    pub owner: FootprintOwner,
    /// Set when a box stands in for the component.
    pub stand_in: Option<StandIn>,
    shapes: Vec<Body>,
    boxes: Vec<Body>,
    placed: Arc<PlacedFootprint>,
    thickness: Length,
    found: Found,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StandIn {
    pub reason: Reason,
    /// If not, the box has a height that says nothing about the component (D47).
    pub is_height_known: bool,
}

/// Why a component is shown as a box.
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
        let height = placed.footprint.height.filter(|height| height.nm() >= SMALLEST);
        let reason = match &found {
            Found::Nothing if !is_component(placed, height) => return None,
            Found::Nothing => Some(Reason::NoShape),
            Found::Loading => Some(Reason::Loading),
            Found::Unusable { file, reason } => Some(Reason::Unusable { file: file.clone(), reason: reason.clone() }),
            Found::Loaded(_) => None,
        };
        let place = Place::on_board(placed.at, placed.angle, placed.side, thickness);
        let (bodies, boxes) = match &found {
            Found::Loaded(loaded) => {
                let places = loaded.iter().zip(placed.footprint.models.iter().map(|model| place.of_shape(model)));
                let bodies = places.clone().map(|(shape, place)| Body::new(shape.solid.clone(), place));
                let boxes = places.map(|(shape, place)| Body::new(shape.around.clone(), place.moved(shape.middle)));
                (bodies.collect(), boxes.collect())
            }
            _ => (Vec::new(), vec![stand_in(&placed.footprint, height.unwrap_or(USUAL_HEIGHT), place, shapes)]),
        };
        Some(Arc::new(Self {
            owner: placed.owner,
            stand_in: reason.map(|reason| StandIn { reason, is_height_known: height.is_some() }),
            shapes: bodies,
            boxes,
            placed: placed.clone(),
            thickness,
            found,
        }))
    }

    /// The footprint that it is made from.
    pub fn placed(&self) -> &PlacedFootprint {
        &self.placed
    }

    /// Its 3D shapes, or the box that stands in for them.
    pub fn bodies(&self) -> &[Body] {
        if self.stand_in.is_some() { &self.boxes } else { &self.shapes }
    }

    /// For sheets, which show only boxes (A140): one around each 3D shape, or the one that stands in for them.
    pub fn boxes(&self) -> &[Body] {
        &self.boxes
    }

    fn is_made_from(&self, placed: &Arc<PlacedFootprint>, thickness: Length, found: &Found) -> bool {
        let is_same = Arc::ptr_eq(&self.placed, placed) || self.placed == *placed;
        is_same && self.thickness == thickness && self.found.is_same(found)
    }
}

/// Without a 3D shape, a footprint can also be a hole for a screw, a logo or a mark for the assembly machine. Whoever
/// enters a height decides it: with a height of zero nothing stands there.
fn is_component(placed: &PlacedFootprint, height: Option<Length>) -> bool {
    let is_listed = placed.presence.in_bill || placed.presence.in_placement;
    height.is_some() || (is_listed && placed.footprint.height.is_none())
}

fn stand_in(footprint: &Footprint, height: Length, place: Place, shapes: &Shapes) -> Body {
    let covered = covered(footprint);
    let [x, y] = covered.center().mm();
    let solid = shapes.cuboid([covered.width(), covered.height(), height.nm()]);
    Body::new(solid, place.moved([x, y, 0.0]))
}

/// What the component covers of its footprint: its body as it is drawn, otherwise its courtyard, otherwise its pads.
fn covered(footprint: &Footprint) -> Bounds {
    let drawn = |layer: Layer| {
        let drawings = footprint.drawings.iter().filter(|drawing| drawing.layer == layer);
        drawings.filter_map(|drawing| around(&drawing.shape)).reduce(Bounds::and)
    };
    let pads = || Bounds::around(&footprint.pads.iter().flat_map(Pad::patches).collect::<Vec<Patch>>());
    let is_area = |bounds: &Bounds| bounds.width().min(bounds.height()) >= SMALLEST;
    let body = drawn(Layer::Body(Side::Front)).filter(is_area);
    let body_or_courtyard = body.or_else(|| drawn(Layer::Courtyard(Side::Front)).filter(is_area));
    body_or_courtyard.or_else(|| pads().filter(is_area)).unwrap_or(DOT)
}

/// Around the lines themselves, not around what the pen adds to them.
fn around(shape: &Shape) -> Option<Bounds> {
    match shape {
        Shape::Circle { center, radius } => Patch::disc(*center, radius.nm()).bounds(),
        _ => Bounds::of(shape.path()),
    }
}
