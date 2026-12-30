//! Solids with a level underside and top and upright sides, as an extruded sketch makes them.

mod extrusion;
mod look;
mod topology;

use allsmith_sketch_outline::Region;

pub(crate) use extrusion::Extrusion;
pub(crate) use look::{Cap, add_sides, as_one_face};

/// An area that reaches from z = 0 up to a height.
#[derive(Clone, Copy)]
pub(crate) struct Prism<'a> {
    pub area: &'a Region,
    pub height: f64,
}
