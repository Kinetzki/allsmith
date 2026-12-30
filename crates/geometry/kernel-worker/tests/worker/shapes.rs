//! Steps that many tests start with.

use allsmith_doc_model::{BodyOperation, ExtrudeDirection, FeatureId, FeatureKind};

use crate::part::{GROUND, Part};

pub const NEW: BodyOperation = BodyOperation::NewBody;
pub const JOIN: BodyOperation = BodyOperation::Join { target: None };
pub const CUT: BodyOperation = BodyOperation::Cut { target: None };
pub const INTERSECT: BodyOperation = BodyOperation::Intersect { target: None };

pub fn extrude(sketch: FeatureId, distance: f64, operation: BodyOperation) -> FeatureKind {
    FeatureKind::Extrude {
        sketch,
        distance,
        direction: ExtrudeDirection::Normal,
        until: None,
        other_side: None,
        operation,
    }
}

/// Adds a block between two corners that stands on the ground plane.
pub fn add_block(part: &mut Part, from: [f64; 2], to: [f64; 2], height: f64, operation: BodyOperation) -> FeatureId {
    let sketch = part.sketch(GROUND, |draw| {
        draw.rectangle(from, to);
    });
    part.add(extrude(sketch, height, operation))
}

/// A block of 10 x 20 x 30 mm with a corner at the origin.
pub fn block() -> (Part, FeatureId) {
    let mut part = Part::new();
    let feature = add_block(&mut part, [0.0, 0.0], [10.0, 20.0], 30.0, BodyOperation::NewBody);
    (part, feature)
}
