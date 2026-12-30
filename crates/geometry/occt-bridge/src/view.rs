use crate::{
    Frame, Meshed, MoreLines, OcctError, PlacedShape, Shape, ViewStretches,
    ffi::bridge::{self, Line2},
};

type Polyline = Vec<[f64; 2]>;

/// Lines in the view frame: X along its `x_direction`, the viewer on the side of its normal.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct View {
    pub visible: Vec<Polyline>,
    pub hidden: Vec<Polyline>,
    pub smooth: Vec<Polyline>,
}

/// Finds the visible lines of an orthographic view. Curves become lines within `tolerance`.
pub fn project(items: &[PlacedShape], view: &Frame, more: MoreLines, tolerance: f64) -> Result<View, OcctError> {
    let data = bridge::project(&PlacedShape::to_ffi(items), view, more, tolerance)?;
    let [visible, hidden, smooth] = [data.visible, data.hidden, data.smooth].map(polylines);
    Ok(View { visible, hidden, smooth })
}

/// The same along the triangles that the bodies keep, which takes a fraction of the time for many bodies or a thread.
/// Each body comes with the first three rows of its matrix. A face without triangles neither shows nor hides anything.
pub fn project_meshed(
    bodies: &[(Meshed, [f64; 12])],
    view: &Frame,
    more: MoreLines,
) -> Result<ViewStretches, OcctError> {
    let placed: Vec<PlacedShape> = bodies.iter().map(|(body, matrix)| body.placed(*matrix)).collect();
    Ok(bridge::project_meshed(&PlacedShape::to_ffi(&placed), view, more)?)
}

/// The loops of a planar face in the view frame, outer one first.
pub fn outline(shape: &Shape, face: u32, view: &Frame, tolerance: f64) -> Result<Vec<Polyline>, OcctError> {
    Ok(polylines(bridge::outline(&shape.0, face, view, tolerance)?))
}

fn polylines(lines: Vec<Line2>) -> Vec<Polyline> {
    lines.into_iter().map(|line| line.points.as_chunks().0.to_vec()).collect()
}
