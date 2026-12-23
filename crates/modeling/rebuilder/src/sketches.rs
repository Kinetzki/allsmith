//! Sketches with their solved positions.

use std::collections::BTreeMap;

use allsmith_doc_model::{EntityId, Feature, FeatureKind, Point2, Sketch, SketchEdit, SketchGeometry};

use crate::status::BuiltPart;

/// The feature as the worker gets it: a sketch has its solved points and no constraints, since
/// those shape nothing any more. A constraint change that moves no point then rebuilds nothing.
pub(crate) fn prepared(feature: &Feature, built: &BuiltPart) -> Feature {
    let FeatureKind::Sketch { sketch } = &feature.kind else {
        return feature.clone();
    };
    let empty = (BTreeMap::new(), BTreeMap::new());
    let points = built.sketch_points.get(&feature.id).unwrap_or(&empty.0);
    let radii = built.sketch_radii.get(&feature.id).unwrap_or(&empty.1);
    Feature { kind: FeatureKind::Sketch { sketch: placed(sketch, points, radii) }, ..feature.clone() }
}

/// The edits that give a drawn sketch its solved positions.
pub(crate) fn settling(
    drawn: &Sketch,
    points: &BTreeMap<EntityId, Point2>,
    radii: &BTreeMap<EntityId, f64>,
) -> Vec<SketchEdit> {
    let edits = drawn.entities.iter().filter_map(|entity| match &entity.geometry {
        SketchGeometry::Point { at } => {
            let to = *points.get(&entity.id).filter(|solved| *solved != at)?;
            Some(SketchEdit::MovePoint { point: entity.id, to })
        }
        SketchGeometry::Circle { radius, .. } => {
            let radius = *radii.get(&entity.id).filter(|solved| *solved != radius)?;
            Some(SketchEdit::SetCircleRadius { circle: entity.id, radius })
        }
        SketchGeometry::Line { .. } | SketchGeometry::Arc { .. } => None,
    });
    edits.collect()
}

fn placed(sketch: &Sketch, points: &BTreeMap<EntityId, Point2>, radii: &BTreeMap<EntityId, f64>) -> Sketch {
    let mut entities = sketch.entities.clone();
    for entity in &mut entities {
        match &mut entity.geometry {
            SketchGeometry::Point { at } => *at = points.get(&entity.id).copied().unwrap_or(*at),
            SketchGeometry::Circle { radius, .. } => *radius = radii.get(&entity.id).copied().unwrap_or(*radius),
            SketchGeometry::Line { .. } | SketchGeometry::Arc { .. } => {}
        }
    }
    Sketch { plane: sketch.plane.clone(), entities, constraints: Vec::new() }
}
