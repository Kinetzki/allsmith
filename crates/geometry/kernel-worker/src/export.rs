use std::{
    collections::{HashMap, hash_map::Entry},
    rc::Rc,
};

use allsmith_kernel_proto::Tolerance;
use allsmith_occt_bridge::{PlacedShape, Shape, compound, write_step};

use crate::{
    error::{Attempt, Rejection, Result, rejected},
    mesh,
    placed::PlacedPart,
    state::PartState,
    stl,
};

/// One STEP product per part, holding all of its bodies.
pub fn step(items: &[PlacedPart]) -> Result<Vec<u8>> {
    // Only uses of the very same shape become one product.
    let mut shapes: HashMap<*const PartState, Shape> = HashMap::new();
    let mut parts: Vec<PlacedShape> = Vec::new();
    for item in items.iter().filter(|item| !item.state.bodies.is_empty()) {
        let shape = match shapes.entry(Rc::as_ptr(&item.state)) {
            Entry::Occupied(known) => known.get().clone(),
            Entry::Vacant(place) => place.insert(whole(&item.state)?).clone(),
        };
        parts.push(item.with_shape(shape));
    }
    if parts.is_empty() {
        return Err(rejected("there is no body to export"));
    }
    write_step(&parts).attempt("the STEP file could not be written")
}

fn whole(part: &PartState) -> Result<Shape> {
    let bodies: Vec<Shape> = part.bodies.iter().map(|body| body.solid.shape.clone()).collect();
    match bodies.as_slice() {
        [single] => Ok(single.clone()),
        several => Ok(compound(several).map_err(Rejection::from)?),
    }
}

/// All bodies in one binary STL, which knows neither parts nor units.
pub fn stl(items: &[PlacedPart]) -> Result<Vec<u8>> {
    let mut triangles = Vec::new();
    for item in items {
        for body in &item.state.bodies {
            triangles.extend(stl::triangles(&mesh::mesh(body, Tolerance::default())?, &item.placement));
        }
    }
    if triangles.is_empty() {
        return Err(rejected("there is no body to export"));
    }
    stl::encode(&triangles).ok_or_else(|| rejected("the model has too many triangles for an STL file"))
}
