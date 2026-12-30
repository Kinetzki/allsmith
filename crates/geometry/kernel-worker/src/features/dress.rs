//! Changes to the faces and edges of an existing body.

use std::collections::BTreeMap;

use allsmith_doc_model::{FeatureId, SecondSize, ShapeRef};
use allsmith_occt_bridge::{Built, OcctError, Origin, Relation, Shape};
use allsmith_shape_refs::names::blend_name;

use crate::{
    error::{Attempt, Rejection, Result, positive, rejected},
    named::{NamedShape, kept_name},
    state::PartState,
};

pub fn fillet(state: &mut PartState, feature: FeatureId, edges: &[ShapeRef], radius: f64) -> Result<()> {
    positive("the radius", radius)?;
    let what = format!("a {radius} mm fillet does not work on these edges");
    dress(state, feature, edges, ["fillet", "inner"], &what, |body, edges| {
        allsmith_occt_bridge::fillet(body, edges, radius)
    })
}

pub fn chamfer(
    state: &mut PartState,
    feature: FeatureId,
    edges: &[ShapeRef],
    distance: f64,
    second: Option<&SecondSize>,
) -> Result<()> {
    let roles = ["chamfer", "inner"];
    positive("the distance", distance)?;
    let Some(second) = second else {
        let what = format!("a {distance} mm chamfer does not work on these edges");
        return dress(state, feature, edges, roles, &what, |body, edges| {
            allsmith_occt_bridge::chamfer(body, edges, distance)
        });
    };
    positive("the second distance", second.distance)?;
    let on = state.find(&second.on)?;
    let around = state.bodies[on.body].solid.shape.edges().map_err(Rejection::from)?;
    for edge in edges {
        let found = state.find(edge)?;
        if found.body != on.body || !around[found.shape].sides.contains(&(on.shape as u32)) {
            return Err(rejected("the face for the second size is not at every one of the edges"));
        }
    }
    let what = format!("a chamfer of {distance} by {} mm does not work on these edges", second.distance);
    dress(state, feature, edges, roles, &what, |body, edges| {
        allsmith_occt_bridge::uneven_chamfer(body, edges, distance, on.shape as u32, second.distance)
    })
}

pub fn shell(
    state: &mut PartState,
    feature: FeatureId,
    openings: &[ShapeRef],
    thickness: f64,
    outward: bool,
) -> Result<()> {
    positive("the thickness", thickness)?;
    let what = format!("walls of {thickness} mm do not work for this body");
    let roles = ["rim", if outward { "outer" } else { "inner" }];
    dress(state, feature, openings, roles, &what, |body, faces| {
        allsmith_occt_bridge::shell(body, faces, thickness, outward)
    })
}

/// Applies `work` to every body that holds some of the referenced shapes. The first role names faces put on an edge or
/// corner, after the faces that met there. The second one names the new sides of walls, after the old ones.
fn dress(
    state: &mut PartState,
    feature: FeatureId,
    references: &[ShapeRef],
    [edge, wall]: [&str; 2],
    what: &str,
    work: impl Fn(&Shape, &[u32]) -> std::result::Result<Built, OcctError>,
) -> Result<()> {
    if references.is_empty() {
        return Err(rejected("no edge or face is selected"));
    }
    let mut chosen: BTreeMap<usize, Vec<u32>> = BTreeMap::new();
    for reference in references {
        let found = state.find(reference)?;
        chosen.entry(found.body).or_default().push(found.shape as u32);
    }
    let feature = feature.to_string();
    for (body, shapes) in chosen {
        let before = state.bodies[body].solid.clone();
        let built = work(&before.shape, &shapes).attempt(what)?;
        let name = |origin: &Origin| match origin.relation {
            Relation::Kept => kept_name(origin, &[&before]),
            Relation::FromFace => Some(format!("{feature}/{wall}/{}", before.names[origin.source as usize])),
            Relation::FromEdge | Relation::FromVertex => {
                let around: Vec<&str> =
                    origin.around.iter().map(|face| before.names[*face as usize].as_str()).collect();
                Some(blend_name(&feature, edge, &around))
            }
            _ => None,
        };
        state.bodies[body].solid = NamedShape::new(built, &feature, name).map_err(Rejection::from)?;
    }
    Ok(())
}
