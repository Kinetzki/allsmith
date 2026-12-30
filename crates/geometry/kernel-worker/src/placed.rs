//! Parts put into an assembly.

use std::rc::Rc;

use allsmith_doc_model::Point3;
use allsmith_kernel_proto::PlacedState;
use allsmith_occt_bridge::{PlacedShape, Shape, transformed};
use glam::{DAffine3, DVec3};

use crate::{
    Worker,
    error::{Rejection, Result, rejected},
    placement::{rigid, rows},
    state::PartState,
};

pub struct PlacedPart {
    pub name: String,
    pub state: Rc<PartState>,
    pub placement: DAffine3,
}

impl Worker {
    pub(crate) fn placed(&mut self, items: &[PlacedState]) -> Result<Vec<PlacedPart>> {
        items.iter().map(|item| self.place(item)).collect()
    }

    pub(crate) fn place(&mut self, item: &PlacedState) -> Result<PlacedPart> {
        let placement = rigid(&item.transform);
        Ok(PlacedPart {
            name: item.name.clone(),
            state: self.state(item.state)?,
            placement: placement.ok_or_else(|| rejected(format!("{} has an invalid placement", item.name)))?,
        })
    }
}

impl PlacedPart {
    /// Where a point of the part is in the assembly.
    pub fn in_assembly(&self, point: Point3) -> Point3 {
        self.placement.transform_point3(DVec3::from_array(point)).to_array()
    }

    /// Each body where it stands in the assembly.
    pub fn moved_bodies(&self) -> Result<Vec<Shape>> {
        let matrix = rows(&self.placement);
        let moved = self.state.bodies.iter().map(|body| Ok(transformed(&body.solid.shape, &matrix)?.shape));
        let moved: std::result::Result<Vec<Shape>, allsmith_occt_bridge::OcctError> = moved.collect();
        Ok(moved.map_err(Rejection::from)?)
    }

    pub fn with_shape(&self, shape: Shape) -> PlacedShape {
        PlacedShape { shape, name: self.name.clone(), matrix: rows(&self.placement) }
    }
}
