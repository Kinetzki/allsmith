use allsmith_doc_model::{
    AxisRef, BodyOperation, ExtrudeDirection, ExtrudeEnd, Feature, FeatureId, FeatureKind, HoleDepth, HoleStyle,
};

use crate::{drawing::Drawing, size::Size};

pub const NEW: BodyOperation = BodyOperation::NewBody;
pub const JOIN: BodyOperation = BodyOperation::Join { target: None };
pub const CUT: BodyOperation = BodyOperation::Cut { target: None };

/// Steps with names. Each body comes from an outline that is named after it.
#[derive(Default)]
pub struct Steps(pub Vec<Feature>);

impl Steps {
    pub fn up(&mut self, name: &str, outline: Drawing, distance: impl Into<Size>, operation: BodyOperation) {
        self.extrude(name, outline, distance.into(), ExtrudeDirection::Normal, operation);
    }

    pub fn down(&mut self, name: &str, outline: Drawing, distance: impl Into<Size>, operation: BodyOperation) {
        self.extrude(name, outline, distance.into(), ExtrudeDirection::Reverse, operation);
    }

    /// Takes away everything above an outline.
    pub fn cut_above(&mut self, name: &str, outline: Drawing) {
        let sketch = self.outline(name, outline);
        let (direction, until) = (ExtrudeDirection::Normal, Some(ExtrudeEnd::ThroughAll));
        let cut = FeatureKind::Extrude { sketch, distance: 0.0, direction, until, other_side: None, operation: CUT };
        self.add(name, cut, None);
    }

    /// Drills down from the points of a drawing, through everything unless it says how deep.
    pub fn drill(&mut self, name: &str, places: Drawing, diameter: f64, depth: Option<Size>) {
        let sketch = self.outline(name, places);
        let formula = depth.as_ref().and_then(|depth| depth.formula.clone());
        let depth = depth.map_or(HoleDepth::Through, |depth| HoleDepth::Blind { depth: depth.value });
        let (style, thread, target) = (HoleStyle::Simple, None, None);
        let hole = FeatureKind::Hole { sketch, diameter, depth, style, thread, target };
        self.add(name, hole, formula.map(|formula| ("depth.depth", formula)));
    }

    fn extrude(
        &mut self,
        name: &str,
        outline: Drawing,
        distance: Size,
        direction: ExtrudeDirection,
        operation: BodyOperation,
    ) {
        let sketch = self.outline(name, outline);
        let Size { value, formula } = distance;
        let (until, other_side) = (None, None);
        let extrude = FeatureKind::Extrude { sketch, distance: value, direction, until, other_side, operation };
        self.add(name, extrude, formula.map(|formula| ("distance", formula)));
    }

    /// Turns half a section once around the axis.
    pub fn round(&mut self, name: &str, section: Drawing, operation: BodyOperation) {
        let sketch = self.outline(name, section);
        self.add(name, FeatureKind::Revolve { sketch, axis: AxisRef::Z, angle: 360.0, operation }, None);
    }

    fn outline(&mut self, name: &str, drawing: Drawing) -> FeatureId {
        let height = drawing.height.map(|formula| ("sketch.plane.offset", formula));
        self.add(&format!("{name} outline"), FeatureKind::Sketch { sketch: drawing.sketch }, height)
    }

    /// One of its numbers can follow a formula.
    fn add(&mut self, name: &str, kind: FeatureKind, formula: Option<(&str, String)>) -> FeatureId {
        let formulas = formula.into_iter().map(|(place, formula)| (place.to_owned(), formula)).collect();
        let step = Feature { name: name.to_owned(), formulas, ..Feature::new(kind) };
        let id = step.id;
        self.0.push(step);
        id
    }
}
