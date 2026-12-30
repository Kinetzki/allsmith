use allsmith_doc_model::{AxisRef, BodyOperation, ExtrudeDirection, Feature, FeatureId, FeatureKind};

use crate::drawing::Drawing;

pub const NEW: BodyOperation = BodyOperation::NewBody;
pub const JOIN: BodyOperation = BodyOperation::Join { target: None };
pub const CUT: BodyOperation = BodyOperation::Cut { target: None };

/// Steps with names. Each body comes from an outline that is named after it.
#[derive(Default)]
pub struct Steps(pub Vec<Feature>);

impl Steps {
    pub fn up(&mut self, name: &str, outline: Drawing, distance: f64, operation: BodyOperation) {
        self.extrude(name, outline, distance, ExtrudeDirection::Normal, operation);
    }

    pub fn down(&mut self, name: &str, outline: Drawing, distance: f64, operation: BodyOperation) {
        self.extrude(name, outline, distance, ExtrudeDirection::Reverse, operation);
    }

    fn extrude(
        &mut self,
        name: &str,
        outline: Drawing,
        distance: f64,
        direction: ExtrudeDirection,
        operation: BodyOperation,
    ) {
        let sketch = self.outline(name, outline);
        self.add(name, FeatureKind::Extrude { sketch, distance, direction, until: None, other_side: None, operation });
    }

    /// Turns half a section once around the axis.
    pub fn round(&mut self, name: &str, section: Drawing, operation: BodyOperation) {
        let sketch = self.outline(name, section);
        self.add(name, FeatureKind::Revolve { sketch, axis: AxisRef::Z, angle: 360.0, operation });
    }

    fn outline(&mut self, name: &str, drawing: Drawing) -> FeatureId {
        self.add(&format!("{name} outline"), FeatureKind::Sketch { sketch: drawing.sketch })
    }

    fn add(&mut self, name: &str, kind: FeatureKind) -> FeatureId {
        let step = Feature { name: name.to_owned(), ..Feature::new(kind) };
        let id = step.id;
        self.0.push(step);
        id
    }
}
