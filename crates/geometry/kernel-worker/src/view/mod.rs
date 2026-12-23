//! Drawing views: sections are cut first, then hidden lines are removed.

mod lines;
mod section;

use allsmith_kernel_proto::{ProjectedView, ViewRequest};
use allsmith_occt_bridge::{Frame, PlacedShape, Shape, outline};
use glam::{DAffine3, DVec3};

use crate::{
    error::{Attempt, Rejection, Result, rejected},
    placed::PlacedPart,
    placement::rows,
};

/// Deviation of polylines from curves, as a share of the model's size.
const RELATIVE_TOLERANCE: f64 = 2e-5;

/// A body in the assembly and those of its faces that the section plane made.
struct Cut {
    shape: Shape,
    faces: Vec<u32>,
}

pub fn project(items: &[PlacedPart], request: &ViewRequest) -> Result<ProjectedView> {
    let view = frame(request)?;
    let mut bodies: Vec<Cut> = Vec::new();
    for item in items {
        bodies.extend(item.moved_bodies()?.into_iter().map(|shape| Cut { shape, faces: vec![] }));
    }
    if let Some(plane) = &request.section {
        let plane = section::plane(plane)?;
        let cut: Vec<Option<Cut>> =
            bodies.iter().map(|body| section::cut(&body.shape, &plane)).collect::<Result<_>>()?;
        bodies = cut.into_iter().flatten().collect();
    }
    if bodies.is_empty() {
        return Ok(ProjectedView::default());
    }

    let tolerance = size(&bodies)? * RELATIVE_TOLERANCE;
    let mut cut_faces = Vec::new();
    for body in &bodies {
        for face in &body.faces {
            cut_faces.push(outline(&body.shape, *face, &view, tolerance).map_err(Rejection::from)?);
        }
    }
    let in_place =
        |body: Cut| PlacedShape { shape: body.shape, name: String::new(), matrix: rows(&DAffine3::IDENTITY) };
    let placed: Vec<PlacedShape> = bodies.into_iter().map(in_place).collect();
    let lines = allsmith_occt_bridge::project(&placed, &view, tolerance).attempt("the view could not be drawn")?;
    let visible = lines::distinct(lines.visible, &[], tolerance);
    let hidden = lines::distinct(lines.hidden, &visible, tolerance);
    Ok(ProjectedView { visible, hidden, cut_faces })
}

/// X runs along `up × toward_viewer`. An `up` that leans is straightened.
fn frame(request: &ViewRequest) -> Result<Frame> {
    let (toward, up) = (DVec3::from_array(request.toward_viewer), DVec3::from_array(request.up));
    let unit =
        |vector: DVec3| vector.try_normalize().ok_or_else(|| rejected("the view needs two different directions"));
    let normal = unit(toward)?;
    let x_direction = unit(up)?.cross(normal);
    if x_direction.length() < 1e-6 {
        return Err(rejected("the view needs two different directions"));
    }
    Ok(Frame { origin: [0.0; 3], x_direction: x_direction.normalize().to_array(), normal: normal.to_array() })
}

fn size(bodies: &[Cut]) -> Result<f64> {
    let (mut low, mut high) = (DVec3::INFINITY, DVec3::NEG_INFINITY);
    for body in bodies {
        let measures = body.shape.measure().map_err(Rejection::from)?;
        low = low.min(DVec3::from_array(measures.bounds_min));
        high = high.max(DVec3::from_array(measures.bounds_max));
    }
    Ok(low.distance(high))
}
