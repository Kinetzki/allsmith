//! Drawing views: sections are cut first, then hidden lines are removed.

mod joined;
mod lines;
mod section;
mod seen;
mod sightings;

use allsmith_doc_model::ViewLines;
use allsmith_kernel_proto::{Polyline, ProjectedView, ViewRequest};
use allsmith_occt_bridge::{Frame, Meshed, MoreLines, PlacedShape, Shape, View, bounds, outline, transformed};
use glam::{DAffine3, DVec3};

pub use sightings::sightings;

use self::{
    joined::joined,
    section::{Plane, Side},
};
use crate::{
    error::{Attempt, Rejection, Result, rejected},
    look::{self, meshed},
    placed::PlacedPart,
    placement::{Matrix, rows},
};

/// Deviation of polylines from curves, as a share of the model's size.
const RELATIVE_TOLERANCE: f64 = 2e-5;
const FAILED: &str = "the view could not be drawn";

/// A body in the assembly and those of its faces that the section plane made.
struct Cut {
    shape: Shape,
    faces: Vec<u32>,
}

/// Before lines that cover each other are sorted out.
#[derive(Default)]
struct Drawn {
    lines: View,
    cut_faces: Vec<Vec<Polyline>>,
    /// How far lines may be from where they belong.
    tolerance: f64,
}

pub fn project(items: &[PlacedPart], request: &ViewRequest) -> Result<ProjectedView> {
    let view = frame(request)?;
    let plane = request.section.as_ref().map(section::plane).transpose()?;
    let ViewLines { hidden, smooth } = request.lines;
    let more = MoreLines { hidden, smooth };
    let Drawn { lines, cut_faces, tolerance } = if request.from_triangles {
        along_triangles(items, &view, plane.as_ref(), more)?
    } else {
        along_surfaces(items, &view, plane.as_ref(), more)?
    };
    let [visible, smooth, hidden] = lines::distinct([lines.visible, lines.smooth, lines.hidden], tolerance);
    Ok(ProjectedView { visible, hidden, smooth, cut_faces })
}

fn along_surfaces(items: &[PlacedPart], view: &Frame, plane: Option<&Plane>, more: MoreLines) -> Result<Drawn> {
    let mut bodies: Vec<Cut> = Vec::new();
    for item in items {
        bodies.extend(item.moved_bodies()?.into_iter().map(|shape| Cut { shape, faces: vec![] }));
    }
    if let Some(plane) = plane {
        let cut: Vec<Option<Cut>> =
            bodies.iter().map(|body| section::cut(&body.shape, plane)).collect::<Result<_>>()?;
        bodies = cut.into_iter().flatten().collect();
    }
    if bodies.is_empty() {
        return Ok(Drawn::default());
    }

    let tolerance = size(&bodies)? * RELATIVE_TOLERANCE;
    let mut cut_faces = Vec::new();
    for body in &bodies {
        cut_faces.extend(outlines(body, view, tolerance)?);
    }
    let in_place =
        |body: Cut| PlacedShape { shape: body.shape, name: String::new(), matrix: rows(&DAffine3::IDENTITY) };
    let placed: Vec<PlacedShape> = bodies.into_iter().map(in_place).collect();
    let lines = allsmith_occt_bridge::project(&placed, view, more, tolerance).attempt(FAILED)?;
    Ok(Drawn { lines, cut_faces, tolerance })
}

/// Takes the triangles that the parts keep. Only what the plane goes through is meshed anew.
fn along_triangles(items: &[PlacedPart], view: &Frame, plane: Option<&Plane>, more: MoreLines) -> Result<Drawn> {
    let mut bodies: Vec<(Meshed, Matrix)> = Vec::new();
    let mut cut_faces = Vec::new();
    for item in items {
        let (look, matrix) = (item.state.look()?, rows(&item.placement));
        let Some(plane) = plane else {
            bodies.extend(look.bodies().iter().map(|body| (body.clone(), matrix)));
            continue;
        };
        let seen_from_part = plane.seen_from(&item.placement);
        for (triangles, body) in look.bodies().iter().zip(&item.state.bodies) {
            let bounds = bounds(std::slice::from_ref(triangles)).map_err(Rejection::from)?;
            match seen_from_part.side(DVec3::from_array(bounds.min), DVec3::from_array(bounds.max)) {
                Side::Behind => bodies.push((triangles.clone(), matrix)),
                Side::InFront => {}
                Side::Through => {
                    let moved = transformed(&body.solid.shape, &matrix).map_err(Rejection::from)?;
                    let Some(cut) = section::cut(&moved.shape, plane)? else { continue };
                    cut_faces.extend(outlines(&cut, view, look::LINEAR)?);
                    bodies.push((meshed(&cut.shape).attempt(FAILED)?, rows(&DAffine3::IDENTITY)));
                }
            }
        }
    }
    let found = allsmith_occt_bridge::project_meshed(&bodies, view, more).attempt(FAILED)?;
    let lines = View { visible: joined(&found.visible), hidden: joined(&found.hidden), smooth: joined(&found.smooth) };
    Ok(Drawn { lines, cut_faces, tolerance: look::LINEAR })
}

fn outlines(body: &Cut, view: &Frame, tolerance: f64) -> Result<Vec<Vec<Polyline>>> {
    let of_face = |face: &u32| Ok(outline(&body.shape, *face, view, tolerance).map_err(Rejection::from)?);
    body.faces.iter().map(of_face).collect()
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
