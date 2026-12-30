//! Extrusions, and where they end.

use allsmith_doc_model::{BodyOperation, ExtrudeDirection, ExtrudeEnd, FeatureId, ShapeRef, limits::MAX_LENGTH_MM};
use allsmith_occt_bridge::{BooleanKind, Frame, boolean, profile};
use allsmith_sketch_outline::range;
use glam::DVec3;

use super::{
    combine,
    solid::{FLAT, Outline, name_swept, side_name},
    way_through,
};
use crate::{
    datum::{self, PARALLEL},
    error::{Attempt, Rejection, Result, positive, rejected},
    named::NamedShape,
    placement::{in_plane, on_plane},
    sketch::polygon,
    state::PartState,
};

/// How far the block that cuts off a slanted end reaches over on all sides, in millimetres.
const MARGIN: f64 = 1.0;

pub struct Extent<'a> {
    pub distance: f64,
    pub direction: ExtrudeDirection,
    pub until: Option<&'a ExtrudeEnd>,
    pub other_side: Option<f64>,
}

pub fn extrude(
    state: &PartState,
    feature: FeatureId,
    sketch: FeatureId,
    extent: &Extent<'_>,
    operation: BodyOperation,
) -> Result<NamedShape> {
    let Extent { distance, direction, until, other_side } = *extent;
    let is_symmetric = direction == ExtrudeDirection::Symmetric;
    let way = if direction == ExtrudeDirection::Reverse { -1.0 } else { 1.0 };
    let (start, end) = match until {
        None => {
            positive("the distance", distance)?;
            other_side.map_or(Ok(()), |distance| positive("the distance on the other side", distance))?;
            if is_symmetric { (-distance / 2.0, distance / 2.0) } else { (-other_side.unwrap_or(0.0), distance) }
        }
        Some(ExtrudeEnd::ThroughAll) => {
            let body = &state.bodies[combine::target(state, operation.target())?].solid;
            let measures = body.shape.measure().map_err(Rejection::from)?;
            let through = way_through(&measures, DVec3::from_array(state.sketch(sketch)?.frame.origin));
            (if is_symmetric { -through } else { 0.0 }, through)
        }
        Some(ExtrudeEnd::Face { face, offset }) => return up_to(state, feature, sketch, face, *offset, way),
    };
    let (outline, frame) = Outline::new(state, sketch, way * start)?;
    prism(feature, &outline, DVec3::from_array(frame.normal) * way * (end - start))
}

fn prism(feature: FeatureId, outline: &Outline, vector: DVec3) -> Result<NamedShape> {
    let built = allsmith_occt_bridge::extrude(&outline.shape, vector.to_array())
        .attempt("the profile could not be extruded")?;
    name_swept(built, feature, |origin| Some(side_name(feature, outline.entity(origin)?)))
}

/// Up to the plane of a flat face, which may lie at an angle to the sketch.
fn up_to(
    state: &PartState,
    feature: FeatureId,
    sketch: FeatureId,
    face: &ShapeRef,
    offset: f64,
    way: f64,
) -> Result<NamedShape> {
    if !offset.is_finite() {
        return Err(rejected("the distance past the face is not a number"));
    }
    let target = datum::flat_face(state, face, "an extrusion can only end at a flat face")?;
    let (outline, frame) = Outline::new(state, sketch, 0.0)?;
    let along = DVec3::from_array(frame.normal) * way;
    let steepness = along.dot(DVec3::from_array(target.normal));
    if steepness.abs() < PARALLEL {
        return Err(rejected("the face lies along the extrusion, which never reaches it"));
    }
    // Past the face is further along the extrusion, whichever way the face looks.
    let past = DVec3::from_array(target.normal) * steepness.signum();
    let end = DVec3::from_array(target.origin) + past * offset;
    let length = |at| (end - on_plane(&frame, at)).dot(past) / steepness.abs();
    let (shortest, longest) = range(&outline.segments, length);
    if shortest <= FLAT {
        return Err(rejected("the face does not lie in front of the whole sketch in this direction"));
    }
    if longest > MAX_LENGTH_MM {
        return Err(rejected("the extrusion would only reach the face far outside of the model"));
    }
    if longest - shortest <= FLAT {
        return prism(feature, &outline, along * shortest.midpoint(longest));
    }

    let solid = prism(feature, &outline, along * (longest + MARGIN))?;
    let target = Frame { origin: end.to_array(), ..target };
    let on_target = |at| in_plane(&target, (on_plane(&frame, at) + along * length(at)).to_array());
    let [(x0, x1), (y0, y1)] = [0, 1].map(|axis| {
        let (low, high) = range(&outline.segments, |at| on_target(at)[axis]);
        (low - MARGIN, high + MARGIN)
    });
    let base = profile(&target, &[polygon(&[[x0, y0], [x1, y0], [x1, y1], [x0, y1]])]).map_err(Rejection::from)?;
    let what = "the end of the extrusion could not be cut at the face";
    let rest = along * (longest - shortest + 2.0 * MARGIN);
    let rest = allsmith_occt_bridge::extrude(&base.shape, rest.to_array()).attempt(what)?.shape;
    let names = vec![format!("{feature}/cap/end"); rest.face_count()].into();
    let rest = NamedShape { shape: rest, names };
    let built = boolean(&solid.shape, std::slice::from_ref(&rest.shape), BooleanKind::Cut).attempt(what)?;
    let built = built.ok_or_else(|| rejected(what))?;
    Ok(NamedShape::carried(built, &feature.to_string(), &[&solid, &rest]).map_err(Rejection::from)?)
}
