//! Edges of boxes as lines in a plane.

use std::collections::BTreeMap;

use allsmith_doc_model::{PlaneRef, Point3, ShapeKind, ShapeRef};
use glam::DVec3;

use super::{fake_part::FakePart, fake_sketch::frame};
use crate::{EdgeInfo, KernelError, NotDrawn, OutlineCurve, OutlineEnd, OutlinedEdge};

/// Of a face, all of which are flat here.
pub(super) fn borders(part: &FakePart, face: &ShapeRef) -> Result<Vec<Vec<OutlineCurve>>, KernelError> {
    let rings = outline(part, &PlaneRef::on(face.clone()), std::slice::from_ref(face), &BTreeMap::new())?;
    Ok(rings.into_iter().map(|ring| ring.into_iter().filter_map(|edge| edge.curve.ok()).collect()).collect())
}

/// Those in `spoiled` cannot be drawn, for the reason that is given there.
pub(super) fn outline(
    part: &FakePart,
    plane: &PlaneRef,
    shapes: &[ShapeRef],
    spoiled: &BTreeMap<String, NotDrawn>,
) -> Result<Vec<Vec<OutlinedEdge>>, KernelError> {
    let [origin, x, y] = frame(plane, part)?;
    let end = |in_space: Point3| {
        let from_origin = DVec3::from_array(in_space) - origin;
        OutlineEnd { at: [from_origin.dot(x), from_origin.dot(y)], in_space }
    };
    let drawn = |edge: EdgeInfo| {
        let (start, end) = (end(edge.start), end(edge.end));
        let reason = spoiled.get(&edge.reference.name).copied();
        let reason = reason.or((start.at == end.at).then_some(NotDrawn::Point));
        let curve = reason.map_or(Ok(OutlineCurve::Line { start, end }), Err);
        OutlinedEdge { edge: edge.reference, curve }
    };
    let edges = || part.blocks.iter().flat_map(|block| block.topology().edges);
    let ring = |shape: &ShapeRef| match shape.kind {
        ShapeKind::Edge => {
            let missing = || OutlinedEdge { edge: shape.clone(), curve: Err(NotDrawn::Lost) };
            Ok(vec![edges().find(|edge| edge.reference.name == shape.name).map_or_else(missing, drawn)])
        }
        ShapeKind::Face => {
            let lost = || KernelError::RefLost { reference: shape.clone() };
            let (middle, normal, across) = part.face_frame(&shape.name).ok_or_else(lost)?;
            let turn = |edge: &EdgeInfo| {
                let from_middle = DVec3::from_array(edge.origin) - middle;
                from_middle.dot(normal.cross(across)).atan2(from_middle.dot(across))
            };
            let mut around: Vec<_> = edges().filter(|edge| edge.reference.neighbors.contains(&shape.name)).collect();
            around.sort_by(|a, b| turn(a).total_cmp(&turn(b)));
            Ok(around.into_iter().map(drawn).collect())
        }
    };
    shapes.iter().map(ring).collect()
}
