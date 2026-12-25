//! Solids swept from sketches.

use std::collections::BTreeMap;

use allsmith_doc_model::{AxisRef, EntityId, ExtrudeDirection, FeatureId};
use allsmith_occt_bridge::{Built, Frame, Origin, Profile, Relation, Shape};
use allsmith_shape_refs::names::blend_name;
use allsmith_sketch_outline::{Segment, SegmentKind, range};
use glam::DVec3;

use super::combine;
use crate::{
    datum::{self, Axis},
    error::{Attempt, Rejection, Result, millimetres, positive, rejected},
    named::NamedShape,
    placement::on_plane,
    sketch,
    state::PartState,
};

/// Distances and slopes below this count as none when placing profiles.
const FLAT: f64 = 1e-6;

/// The faces of a sketch, with the entity behind each edge of the shape.
struct Outline {
    shape: Shape,
    segments: Vec<Segment>,
    entities: Vec<EntityId>,
}

impl Outline {
    fn new(state: &PartState, sketch: FeatureId, shift: f64) -> Result<(Self, Frame)> {
        let placed = state.sketch(sketch)?;
        let regions = allsmith_sketch_outline::profile(&placed.sketch).map_err(Rejection::from)?;
        let origin = DVec3::from_array(placed.frame.origin) + DVec3::from_array(placed.frame.normal) * shift;
        let frame = Frame { origin: origin.to_array(), ..placed.frame };
        let Profile { shape, edges } =
            allsmith_occt_bridge::profile(&frame, &sketch::regions(&regions)).map_err(Rejection::from)?;
        let (segments, mut entities): (Vec<Segment>, Vec<EntityId>) =
            sketch::curves(&regions).map(|curve| (curve.segment, curve.entity)).unzip();
        for (curve, edge) in sketch::curves(&regions).zip(edges) {
            entities[edge as usize] = curve.entity;
        }
        Ok((Self { shape, segments, entities }, frame))
    }

    /// The sketch entity behind the edge that a face comes from.
    fn entity(&self, origin: &Origin) -> Option<EntityId> {
        self.entities.get(origin.source as usize).copied()
    }

    fn middle(&self, frame: &Frame) -> DVec3 {
        let middle = [0, 1].map(|axis| {
            let (low, high) = range(&self.segments, |at| at[axis]);
            low.midpoint(high)
        });
        on_plane(frame, middle)
    }
}

/// The ends are caps, and `side` names what comes from an edge of the profile.
fn name_swept(built: Built, feature: FeatureId, side: impl Fn(&Origin) -> Option<String>) -> Result<NamedShape> {
    let name = |origin: &Origin| match origin.relation {
        Relation::Start => Some(format!("{feature}/cap/start")),
        Relation::End => Some(format!("{feature}/cap/end")),
        Relation::FromEdge => side(origin),
        _ => None,
    };
    Ok(NamedShape::new(built, &feature.to_string(), name).map_err(Rejection::from)?)
}

fn side_name(feature: FeatureId, entity: EntityId) -> String {
    format!("{feature}/side/{entity}")
}

pub fn extrude(
    state: &PartState,
    feature: FeatureId,
    sketch: FeatureId,
    distance: f64,
    direction: ExtrudeDirection,
) -> Result<NamedShape> {
    positive("the distance", distance)?;
    let (shift, length) = match direction {
        ExtrudeDirection::Normal => (0.0, distance),
        ExtrudeDirection::Reverse => (0.0, -distance),
        ExtrudeDirection::Symmetric => (-distance / 2.0, distance),
    };
    let (outline, frame) = Outline::new(state, sketch, shift)?;
    let built = allsmith_occt_bridge::extrude(&outline.shape, frame.normal.map(|part| part * length))
        .attempt("the profile could not be extruded")?;
    name_swept(built, feature, |origin| Some(side_name(feature, outline.entity(origin)?)))
}

pub fn revolve(
    state: &PartState,
    feature: FeatureId,
    sketch: FeatureId,
    axis: &AxisRef,
    angle: f64,
) -> Result<NamedShape> {
    positive("the angle", angle)?;
    if angle > 360.0 {
        return Err(rejected("the angle must be at most 360 degrees"));
    }
    let axis = datum::axis(state, axis)?;
    let (outline, frame) = Outline::new(state, sketch, 0.0)?;
    check_beside_axis(&outline.segments, &frame, &axis)?;
    let built = allsmith_occt_bridge::revolve(&outline.shape, axis.origin, axis.direction, angle)
        .attempt("the profile could not be revolved")?;
    name_swept(built, feature, |origin| Some(side_name(feature, outline.entity(origin)?)))
}

/// OCCT builds a tangled solid without complaint when the profile lies on both sides.
fn check_beside_axis(segments: &[Segment], frame: &Frame, axis: &Axis) -> Result<()> {
    let (normal, direction) = (DVec3::from_array(frame.normal), DVec3::from_array(axis.direction));
    let from = DVec3::from_array(axis.origin);
    let height = (from - DVec3::from_array(frame.origin)).dot(normal);
    if normal.dot(direction).abs() > FLAT || height.abs() > FLAT {
        return Err(rejected("the axis must lie in the sketch plane"));
    }
    let outward = direction.cross(normal);
    let side = |at: [f64; 2]| (on_plane(frame, at) - from).dot(outward);
    let (low, high) = range(segments, side);
    if low < -FLAT && high > FLAT {
        return Err(rejected("the profile crosses the axis"));
    }
    Ok(())
}

pub fn sweep(state: &PartState, feature: FeatureId, profile: FeatureId, path: FeatureId) -> Result<NamedShape> {
    let (outline, frame) = Outline::new(state, profile, 0.0)?;
    let placed = state.sketch(path)?;
    let (origin, normal) = (DVec3::from_array(frame.origin), DVec3::from_array(frame.normal));
    let height = |at| (on_plane(&placed.frame, at) - origin).dot(normal);
    let middle = outline.middle(&frame);
    let from_middle = |at| on_plane(&placed.frame, at).distance(middle);
    let path = allsmith_sketch_outline::path(&placed.sketch, height, from_middle).map_err(Rejection::from)?;
    check_turns(&outline.segments, &frame, &path.segments, &placed.frame)?;
    let spine =
        allsmith_occt_bridge::path(&placed.frame, &sketch::segments(&path.segments)).map_err(Rejection::from)?;
    let built =
        allsmith_occt_bridge::sweep(&outline.shape, &spine).attempt("the profile could not be swept along the path")?;
    let swept = name_swept(built, feature, |origin| {
        let side = side_name(feature, outline.entity(origin)?);
        // A path of several curves leaves one face per curve along each side.
        let along = origin.around.first().and_then(|segment| path.entities.get(*segment as usize));
        Some(match along.filter(|_| path.entities.len() > 1) {
            Some(along) => format!("{side}/{along}"),
            None => side,
        })
    })?;
    let starts_within_a_curve = path.entities.len() > 1 && path.entities.first() == path.entities.last();
    Ok(if starts_within_a_curve { combine::tidy(swept, feature) } else { swept })
}

/// Where a round profile reaches past the centre of a turn, OCCT builds a tangled solid without
/// complaint.
fn check_turns(profile: &[Segment], frame: &Frame, path: &[Segment], path_frame: &Frame) -> Result<()> {
    let start = on_plane(path_frame, path[0].start);
    let tangent = on_plane(path_frame, path[0].direction()) - on_plane(path_frame, [0.0; 2]);
    let left = DVec3::from_array(path_frame.normal).cross(tangent);
    let normal = DVec3::from_array(frame.normal);
    // Towards the centre within the profile's plane, which may stand at an angle to the path.
    let inward = left - tangent * (normal.dot(left) / normal.dot(tangent));
    let (low, high) = range(profile, |at| (on_plane(frame, at) - start).dot(inward));
    for turn in path.iter().filter(|segment| segment.kind != SegmentKind::Line) {
        let reach = if turn.clockwise { -low } else { high };
        if reach > turn.radius + FLAT {
            return Err(rejected(format!(
                "the path turns with a radius of {}, but the profile reaches {} towards the centre of that turn; \
                 use a larger radius or a smaller profile",
                millimetres(turn.radius),
                millimetres(reach)
            )));
        }
    }
    Ok(())
}

pub fn loft(state: &PartState, feature: FeatureId, profiles: &[FeatureId], ruled: bool) -> Result<NamedShape> {
    let outlines: Vec<Outline> =
        profiles.iter().map(|sketch| Ok(Outline::new(state, *sketch, 0.0)?.0)).collect::<Result<_>>()?;
    let shapes: Vec<Shape> = outlines.iter().map(|outline| outline.shape.clone()).collect();
    let built = allsmith_occt_bridge::loft(&shapes, ruled).attempt("the profiles could not be lofted")?;
    // The curves behind each side, one from every profile it touches.
    let mut behind: BTreeMap<u32, Vec<EntityId>> = BTreeMap::new();
    for origin in built.origins.iter().filter(|origin| origin.relation == Relation::FromEdge) {
        let entity = outlines.get(origin.operand as usize).and_then(|outline| outline.entity(origin));
        behind.entry(origin.face).or_default().extend(entity);
    }
    name_swept(built, feature, |origin| {
        let curves = behind.get(&origin.face)?;
        let first = curves.first()?;
        if behind.values().filter(|curves| curves.first() == Some(first)).count() == 1 {
            return Some(side_name(feature, *first));
        }
        // One curve may lead to several sides, as a circle does to the four of a square.
        let curves: Vec<String> = curves.iter().map(EntityId::to_string).collect();
        Some(blend_name(&feature.to_string(), "side", &curves.iter().map(String::as_str).collect::<Vec<_>>()))
    })
}
