//! Outlines that hold their sizes by rules.

mod on_board;

use allsmith_doc_model::{
    ConstraintId, ConstraintRule, EntityId, PlaneRef, Point2, Sketch, SketchConstraint, SketchEntity, SketchGeometry,
};
use allsmith_fasteners::{ButtonHead, SocketHead};
use allsmith_sketch_tools::{SketchPlace, SketchTool, ToolError, draw};

use crate::size::Size;

pub struct Drawing {
    pub sketch: Sketch,
    /// What the height of its plane follows.
    pub height: Option<String>,
    origin: EntityId,
}

impl Drawing {
    fn on(plane: PlaneRef) -> Self {
        let sketch = Sketch { plane, entities: vec![], constraints: vec![] };
        let mut drawing = Self { sketch, height: None, origin: EntityId::new() };
        drawing.origin = drawing.point([0.0; 2]);
        drawing.rule(ConstraintRule::Fixed { point: drawing.origin, at: [0.0; 2] });
        drawing
    }

    /// Seen from above, at this height.
    pub fn at(height: f64) -> Self {
        Self::on(PlaneRef::Xy { offset: height })
    }

    pub fn circle(mut self, diameter: f64) -> Self {
        self.round(self.origin, diameter);
        self
    }

    pub fn hexagon(mut self, across: f64) -> Result<Self, ToolError> {
        let center = SketchPlace::Point(self.origin);
        let tool = SketchTool::Polygon { center, sides: 6, across, angle: 0.0, construction: false };
        self.sketch = draw(&self.sketch, &tool)?.sketch;
        Ok(self)
    }

    /// Half of a section through a countersunk head whose top is level with the origin.
    pub fn cone(head: &SocketHead, shank: f64) -> Self {
        let mut drawing = Self::on(PlaneRef::Xz { offset: 0.0 });
        let [wide, narrow, depth] = [head.diameter / 2.0, shank / 2.0, -head.height];
        let [edge, neck, middle] = [[wide, 0.0], [narrow, depth], [0.0, depth]].map(|at| drawing.point(at));
        let top = drawing.line(drawing.origin, edge);
        drawing.line(edge, neck);
        let bottom = drawing.line(neck, middle);
        let axis = drawing.line(middle, drawing.origin);
        let origin = drawing.origin;
        drawing.rule(ConstraintRule::Horizontal { line: top });
        drawing.rule(ConstraintRule::Horizontal { line: bottom });
        drawing.rule(ConstraintRule::Vertical { line: axis });
        drawing.rule(ConstraintRule::HorizontalDistance { a: origin, b: edge, value: wide });
        drawing.rule(ConstraintRule::HorizontalDistance { a: middle, b: neck, value: narrow });
        drawing.rule(ConstraintRule::VerticalDistance { a: origin, b: middle, value: depth });
        drawing
    }

    /// Half of a section through a round head that stands on the origin. Its side is a piece of a ball, which is a little
    /// rounder than the norm has it, so that no real head sticks out (A741).
    pub fn dome(ButtonHead { head, flat }: &ButtonHead) -> Self {
        let mut drawing = Self::on(PlaneRef::Xz { offset: 0.0 });
        let [wide, narrow, height] = [head.diameter / 2.0, flat / 2.0, head.height];
        let below = (wide * wide - narrow * narrow - height * height) / (2.0 * height);
        let places = [[wide, 0.0], [narrow, height], [0.0, height], [0.0, -below]];
        let [edge, shoulder, top, center] = places.map(|at| drawing.point(at));
        let origin = drawing.origin;
        let bottom = drawing.line(origin, edge);
        drawing.add(SketchGeometry::Arc { center, start: edge, end: shoulder });
        let lid = drawing.line(shoulder, top);
        let axis = drawing.line(top, origin);
        drawing.rule(ConstraintRule::Horizontal { line: bottom });
        drawing.rule(ConstraintRule::Horizontal { line: lid });
        drawing.rule(ConstraintRule::Vertical { line: axis });
        drawing.rule(ConstraintRule::HorizontalDistance { a: origin, b: edge, value: wide });
        drawing.rule(ConstraintRule::HorizontalDistance { a: top, b: shoulder, value: narrow });
        drawing.rule(ConstraintRule::VerticalDistance { a: origin, b: top, value: height });
        drawing.rule(ConstraintRule::PointOn { point: center, curve: axis });
        drawing
    }

    fn add(&mut self, geometry: SketchGeometry) -> EntityId {
        let entity = SketchEntity::new(geometry);
        let id = entity.id;
        self.sketch.entities.push(entity);
        id
    }

    fn point(&mut self, at: Point2) -> EntityId {
        self.add(SketchGeometry::Point { at })
    }

    fn line(&mut self, start: EntityId, end: EntityId) -> EntityId {
        self.add(SketchGeometry::Line { start, end })
    }

    fn round(&mut self, center: EntityId, diameter: f64) -> EntityId {
        let curve = self.add(SketchGeometry::Circle { center, radius: diameter / 2.0 });
        self.rule(ConstraintRule::Diameter { curve, value: diameter });
        curve
    }

    /// Lets something only help to place other things.
    fn set_construction(&mut self, id: EntityId) {
        self.sketch.entities.iter_mut().filter(|entity| entity.id == id).for_each(|entity| entity.construction = true);
    }

    fn rule(&mut self, rule: ConstraintRule) {
        self.measure(rule, &Size::from(0.0));
    }

    /// A rule whose number follows what the size follows.
    fn measure(&mut self, rule: ConstraintRule, size: &Size) {
        let formula = size.formula.clone();
        self.sketch.constraints.push(SketchConstraint { id: ConstraintId::new(), rule, formula });
    }
}
