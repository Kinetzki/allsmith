//! Sketches with their solved positions.

use std::collections::BTreeMap;

use allsmith_doc_model::{EntityId, Feature, FeatureKind, Point2, Sketch, SketchEntity, SketchGeometry};

use crate::status::BuiltPart;

/// The feature as the worker gets it: a sketch has its solved points, but no constraints and no edges to follow, since
/// those shape nothing any more. Changing them without moving a point then rebuilds nothing.
pub(crate) fn prepared(feature: &Feature, built: &BuiltPart) -> Feature {
    let FeatureKind::Sketch { sketch } = &feature.kind else {
        return feature.clone();
    };
    let empty = (BTreeMap::new(), BTreeMap::new());
    let points = built.sketch_points.get(&feature.id).unwrap_or(&empty.0);
    let radii = built.sketch_radii.get(&feature.id).unwrap_or(&empty.1);
    let mut entities = moved(&sketch.entities, points, radii);
    entities.iter_mut().for_each(|entity| entity.follows = None);
    let sketch = Sketch { plane: sketch.plane.clone(), entities, constraints: Vec::new() };
    Feature { kind: FeatureKind::Sketch { sketch }, ..feature.clone() }
}

/// The same entities with those points and circles in other places that are named.
fn moved(
    entities: &[SketchEntity],
    points: &BTreeMap<EntityId, Point2>,
    radii: &BTreeMap<EntityId, f64>,
) -> Vec<SketchEntity> {
    let mut entities = entities.to_vec();
    for entity in &mut entities {
        match &mut entity.geometry {
            SketchGeometry::Point { at } => *at = points.get(&entity.id).copied().unwrap_or(*at),
            SketchGeometry::Circle { radius, .. } => *radius = radii.get(&entity.id).copied().unwrap_or(*radius),
            SketchGeometry::Line { .. } | SketchGeometry::Arc { .. } => {}
        }
    }
    entities
}
