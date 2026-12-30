//! How two things lie to each other. Each is a whole part, or one of its faces or edges.

use std::rc::Rc;

use allsmith_doc_model::{ShapeKind, ShapeRef};
use allsmith_kernel_proto::Measurement;

use self::datums::Place;
use crate::{
    error::{Attempt, Result, rejected},
    interference::shares_volume,
    look::{Look, meshed},
    placed::PlacedPart,
};

mod datums;

pub struct Thing {
    part: PlacedPart,
    /// The whole part, or only the face or edge.
    look: Rc<Look>,
    is_whole: bool,
    places: Vec<Place>,
}

impl Thing {
    pub fn new(part: PlacedPart, shape: Option<&ShapeRef>) -> Result<Self> {
        let Some(reference) = shape else {
            return Ok(Self { look: part.state.look()?, part, is_whole: true, places: Vec::new() });
        };
        let found = part.state.find(reference)?;
        let topology = part.state.topology()?;
        let (body, described) = (&part.state.bodies[found.body].solid.shape, &topology.bodies[found.body]);
        let (shape, places) = match reference.kind {
            ShapeKind::Face => (body.face(found.shape), datums::of_face(&described.faces[found.shape])),
            ShapeKind::Edge => (body.edge(found.shape), datums::of_edge(&described.edges[found.shape])),
        };
        let look = shape.and_then(|shape| Look::new(vec![meshed(&shape)?]));
        let look = Rc::new(look.attempt("the selected shape could not be measured")?);
        let places = places.into_iter().map(|place| place.moved(&part.placement)).collect();
        Ok(Self { part, look, is_whole: false, places })
    }
}

pub fn measure(first: &Thing, second: &Thing) -> Result<Measurement> {
    let shares_space = first.is_whole && second.is_whole && shares_volume(&first.part, &second.part)?;
    if shares_space {
        return Ok(Measurement { distance: 0.0, points: None, shares_space, angle: None, between: Vec::new() });
    }
    let relative = first.part.placement.inverse() * second.part.placement;
    let nearest = first.look.nearest(&second.look, &relative, f64::INFINITY);
    let nearest = nearest.attempt("the distance could not be measured")?;
    let nearest = nearest.ok_or_else(|| rejected("there is no body to measure"))?;
    Ok(Measurement {
        distance: nearest.length,
        points: Some([nearest.first, nearest.second].map(|point| first.part.in_assembly(point))),
        shares_space,
        angle: datums::angle(&first.places, &second.places),
        between: datums::distances(&first.places, &second.places),
    })
}
