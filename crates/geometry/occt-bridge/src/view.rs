use crate::{
    Frame, OcctError, PlacedShape, Shape,
    ffi::bridge::{self, Line2},
};

type Polyline = Vec<[f64; 2]>;

/// Lines in the view frame: X along its `x_direction`, the viewer on the side of its normal.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct View {
    pub visible: Vec<Polyline>,
    pub hidden: Vec<Polyline>,
}

/// Removes hidden lines from an orthographic view. Curves become lines within `tolerance`.
pub fn project(items: &[PlacedShape], view: &Frame, tolerance: f64) -> Result<View, OcctError> {
    let data = bridge::project(&PlacedShape::to_ffi(items), view, tolerance)?;
    Ok(View { visible: polylines(data.visible), hidden: polylines(data.hidden) })
}

/// The loops of a planar face in the view frame, outer one first.
pub fn outline(shape: &Shape, face: u32, view: &Frame, tolerance: f64) -> Result<Vec<Polyline>, OcctError> {
    Ok(polylines(bridge::outline(&shape.0, face, view, tolerance)?))
}

fn polylines(lines: Vec<Line2>) -> Vec<Polyline> {
    lines.into_iter().map(|line| line.points.as_chunks().0.to_vec()).collect()
}
