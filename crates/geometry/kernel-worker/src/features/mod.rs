//! Builds one feature on top of a part.

mod combine;
mod dress;
mod extrude;
mod hole;
mod import;
mod moving;
mod pattern;
mod solid;
mod splitting;
mod text;
mod thread;

use std::rc::Rc;

use allsmith_doc_model::{BodyOperation, Feature, FeatureKind, Sketch};
use allsmith_occt_bridge::Measures;
use glam::DVec3;

use crate::{
    datum,
    error::{Rejection, Result, positive},
    named::NamedShape,
    state::{PartState, PlacedSketch, Tool},
};

pub fn build(input: &PartState, feature: &Feature, import: Option<&[u8]>) -> Result<PartState> {
    let mut state = input.clone();
    state.remark = None;
    match &feature.kind {
        FeatureKind::Sketch { sketch } => place_sketch(&mut state, feature, sketch)?,
        FeatureKind::Extrude { sketch, distance, direction, until, other_side, operation } => {
            let (distance, direction, other_side) = (*distance, *direction, *other_side);
            let extent = extrude::Extent { distance, direction, until: until.as_ref(), other_side };
            let solid = extrude::extrude(input, feature.id, *sketch, &extent, *operation)?;
            apply(&mut state, feature, vec![solid], *operation)?;
        }
        FeatureKind::Revolve { sketch, axis, angle, operation } => {
            let solid = solid::revolve(input, feature.id, *sketch, axis, *angle)?;
            apply(&mut state, feature, vec![solid], *operation)?;
        }
        FeatureKind::Sweep { profile, path, operation } => {
            let solid = solid::sweep(input, feature.id, *profile, *path)?;
            apply(&mut state, feature, vec![solid], *operation)?;
        }
        FeatureKind::Loft { profiles, ruled, operation } => {
            let solid = solid::loft(input, feature.id, profiles, *ruled)?;
            apply(&mut state, feature, vec![solid], *operation)?;
        }
        FeatureKind::Hole { sketch, diameter, depth, style, thread: _, target } => {
            let operation = BodyOperation::Cut { target: *target };
            let body = &state.bodies[combine::target(&state, *target)?].solid;
            let drill = hole::Drill { diameter: *diameter, depth: *depth, style: *style };
            let cutters = hole::cutters(input, feature.id, *sketch, &drill, body)?;
            apply(&mut state, feature, cutters, operation)?;
        }
        FeatureKind::Text { plane, text, height, depth, x, y, align, angle, reverse, operation } => {
            positive("the depth", *depth)?;
            let goes_in = matches!(operation, BodyOperation::Cut { .. } | BodyOperation::Intersect { .. });
            let depth = if goes_in == *reverse { *depth } else { -depth };
            let frame = text::turned(&datum::plane(input, plane)?, [*x, *y], *angle)?;
            let line = text::Line { text, height: *height, align: *align };
            let letters = text::solid(feature.id, &line, &frame, depth)?;
            apply(&mut state, feature, vec![letters], *operation)?;
        }
        FeatureKind::Thread { face, pitch, length, from_end, left_handed, play } => {
            let (pitch, length, play) = (*pitch, *length, *play);
            let (from_end, left_handed) = (*from_end, *left_handed);
            let thread = thread::Thread { face, pitch, length, from_end, left_handed, play };
            thread::cut(&mut state, feature.id, &thread)?;
        }
        FeatureKind::Fillet { edges, radius } => dress::fillet(&mut state, feature.id, edges, *radius)?,
        FeatureKind::Chamfer { edges, distance, second } => {
            dress::chamfer(&mut state, feature.id, edges, *distance, second.as_ref())?;
        }
        FeatureKind::Shell { openings, thickness, outward } => {
            dress::shell(&mut state, feature.id, openings, *thickness, *outward)?;
        }
        FeatureKind::LinearPattern { source, axis, spacing, count, second } => {
            let row = |axis, spacing, count| pattern::Row::new(datum::axis(input, axis)?, spacing, count);
            let first = row(axis, *spacing, *count)?;
            let second = second.as_ref().map(|second| row(&second.axis, second.spacing, second.count)).transpose()?;
            pattern::repeat(&mut state, feature.id, source, &pattern::linear(&first, second.as_ref())?)?;
        }
        FeatureKind::CircularPattern { source, axis, angle, count } => {
            let places = pattern::circular(datum::axis(input, axis)?, *angle, *count)?;
            pattern::repeat(&mut state, feature.id, source, &places)?;
        }
        FeatureKind::Mirror { source, plane } => {
            let place = pattern::Place::copy(1, crate::placement::mirror(&datum::plane(input, plane)?));
            pattern::repeat(&mut state, feature.id, source, &[place])?;
        }
        FeatureKind::MoveBodies { bodies, motion, copies } => {
            let motion = moving::motion(input, motion)?;
            moving::move_bodies(&mut state, feature.id, bodies, &motion, *copies)?;
        }
        FeatureKind::SplitBody { body, plane, keep } => {
            splitting::split(&mut state, feature.id, *body, datum::plane(input, plane)?, *keep)?;
        }
        FeatureKind::Boolean { target, tools, operation } => {
            combine::bodies(&mut state, feature.id, *target, tools, *operation)?;
        }
        FeatureKind::Imported { .. } => import::solids(&mut state, feature.id, import)?,
    }
    state.forget_descriptions();
    Ok(state)
}

fn place_sketch(state: &mut PartState, feature: &Feature, sketch: &Sketch) -> Result<()> {
    let frame = datum::plane(state, &sketch.plane)?;
    allsmith_sketch_outline::check(sketch).map_err(Rejection::from)?;
    state.sketches.insert(feature.id, PlacedSketch { frame, sketch: Rc::new(sketch.clone()) });
    Ok(())
}

/// Long enough to leave the body from there in any direction, so patterns may turn what goes through it.
fn way_through(body: &Measures, from: DVec3) -> f64 {
    let (low, high) = (DVec3::from_array(body.bounds_min), DVec3::from_array(body.bounds_max));
    2.0 * (from.distance(low.midpoint(high)) + low.distance(high))
}

/// Adds the solids to the part and keeps them, so patterns can repeat them.
fn apply(state: &mut PartState, feature: &Feature, solids: Vec<NamedShape>, operation: BodyOperation) -> Result<()> {
    let operation = combine::apply(state, feature.id, &solids, operation)?;
    state.tools.push((feature.id, Rc::new(Tool { solids, operation })));
    Ok(())
}
