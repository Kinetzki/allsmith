//! Where the parts of a view can be seen, on the triangles that they keep.

use allsmith_doc_model::Point2;
use allsmith_kernel_proto::ViewRequest;
use allsmith_occt_bridge::stored_mesh;
use glam::{DAffine3, DMat3, DVec3};

use super::{
    frame, section,
    seen::{Cut, Piece, sightings as seen},
};
use crate::{
    error::{Rejection, Result, rejected},
    look::LINEAR,
    placed::PlacedPart,
};

/// Points for each group, in the coordinates of the view. `groups` says to which one each item belongs.
pub fn sightings(items: &[PlacedPart], groups: &[u32], request: &ViewRequest) -> Result<Vec<Vec<Point2>>> {
    if groups.len() != items.len() {
        return Err(rejected("every item needs a group"));
    }
    let count = groups.iter().max().map_or(0, |last| *last as usize + 1);
    if count > items.len() {
        return Err(rejected("groups are counted from 0"));
    }
    let frame = frame(request)?;
    let (right, toward_viewer) = (DVec3::from_array(frame.x_direction), DVec3::from_array(frame.normal));
    let turned = DMat3::from_cols(right, toward_viewer.cross(right), toward_viewer).transpose();
    let cut = request.section.as_ref().map(section::plane).transpose()?.map(|plane| {
        let (normal, offset) = plane.normal_form();
        Cut { normal: turned * normal, offset, tolerance: LINEAR }
    });

    let mut pieces = Vec::with_capacity(items.len());
    for (item, group) in items.iter().zip(groups) {
        let look = item.state.look()?;
        if look.bodies().is_empty() {
            continue;
        }
        let mesh = stored_mesh(look.bodies()).map_err(Rejection::from)?;
        let to_view = DAffine3::from_mat3(turned) * item.placement;
        let point = |at: &[f32; 3]| to_view.transform_point3(at.map(f64::from).into());
        let points = mesh.positions.as_chunks::<3>().0.iter().map(point).collect();
        pieces.push(Piece { points, corners: mesh.indices, thing: *group as usize });
    }
    Ok(seen(&pieces, count, cut.as_ref()))
}
