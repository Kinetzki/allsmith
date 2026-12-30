//! What a tool leaves behind holds together by itself, with not one rule more than that takes.

use allsmith_doc_model::{ConstraintRule, EntityId, SketchConstraint};
use allsmith_sketch_tools::{SketchPlace, SketchTool};

use crate::common::*;

/// A sketch with a tool to use on it.
struct Case {
    name: &'static str,
    drawing: Drawing,
    tool: SketchTool,
}

/// Curves of which nothing can move, held by as few rules as that takes.
struct Held {
    name: &'static str,
    drawing: Drawing,
    curves: Vec<EntityId>,
    corner: EntityId,
}

impl Held {
    fn with(&self, tool: SketchTool) -> Case {
        Case { name: self.name, drawing: self.copy(), tool }
    }

    fn copy(&self) -> Drawing {
        Drawing(self.drawing.0.clone())
    }
}

fn triangle() -> Held {
    let mut drawing = Drawing::new();
    let (curves, corners) = drawing.outline(&[[0.0, 0.0], [40.0, 0.0], [10.0, 30.0]]);
    drawing.pin();
    Held { name: "triangle", drawing, curves, corner: corners[1] }
}

fn angle() -> Held {
    let mut drawing = Drawing::new();
    let (curves, ends) = drawing.lines(&[[0.0, 20.0], [0.0, 0.0], [30.0, 5.0]]);
    drawing.pin();
    Held { name: "angle", drawing, curves, corner: ends[1] }
}

fn half_disc() -> Held {
    let mut drawing = Drawing::new();
    let (chord, ends) = drawing.lines(&[[-20.0, 0.0], [20.0, 0.0]]);
    let center = drawing.point([0.0, 0.0]);
    let bow = drawing.arc(center, ends[1], ends[0]);
    drawing.rule(ConstraintRule::Fixed { point: center, at: [0.0, 0.0] });
    drawing.rule(ConstraintRule::Fixed { point: ends[1], at: [20.0, 0.0] });
    drawing.rule(ConstraintRule::Horizontal { line: chord[0] });
    Held { name: "half disc", drawing, curves: vec![chord[0], bow], corner: ends[0] }
}

fn slot() -> Held {
    let empty = Drawing::new();
    let [from, to] = [[0.0, 0.0], [30.0, 0.0]].map(SketchPlace::At);
    let slot = SketchTool::Slot { from, to, width: 12.0, construction: false };
    let mut drawing = Drawing(empty.with(slot).sketch);
    let curves = new_curves(&empty.0, &drawing.0);
    let first = drawing.0.entities[0].id;
    drawing.rule(ConstraintRule::Fixed { point: first, at: [0.0, 0.0] });
    Held { name: "slot", drawing, curves, corner: first }
}

fn cases() -> Vec<Case> {
    let held = [triangle(), half_disc(), angle(), slot()];
    let [triangle, half_disc, angle, slot] = &held;
    let mut cases = Vec::new();
    for shape in [triangle, half_disc, angle] {
        cases.push(shape.with(SketchTool::RoundCorner { point: shape.corner, radius: 2.0 }));
        cases.push(shape.with(SketchTool::BevelCorner { point: shape.corner, size: 2.0 }));
    }
    let sides = geometry(&triangle.drawing.0, triangle.curves[1]).unwrap().points();
    let [from, to] = [sides[0], sides[1]].map(SketchPlace::Point);
    cases.push(triangle.with(SketchTool::Slot { from, to, width: 4.0, construction: false }));
    for sides in [5, 6] {
        let polygon = SketchTool::Polygon { center: from, sides, across: 4.0, angle: 90.0, construction: false };
        cases.push(triangle.with(polygon));
    }
    for (shape, count) in [(triangle, 3), (half_disc, 2), (slot, 4), (angle, 2), (angle, 1)] {
        for distance in [2.0, -2.0] {
            let curves = shape.curves[..count].to_vec();
            cases.push(shape.with(SketchTool::Offset { curves, distance, closed: false }));
        }
    }
    for shape in [triangle, half_disc, slot] {
        let mut drawing = shape.copy();
        let (line, ends) = drawing.lines(&[[-50.0, 0.0], [-40.0, 60.0]]);
        drawing.rule(ConstraintRule::Fixed { point: ends[0], at: [-50.0, 0.0] });
        drawing.rule(ConstraintRule::Fixed { point: ends[1], at: [-40.0, 60.0] });
        let tool = SketchTool::Mirror { entities: shape.curves.clone(), line: line[0] };
        cases.push(Case { name: shape.name, drawing, tool });
    }

    let mut crossed = Drawing::new();
    let (level, _) = crossed.lines(&[[0.0, 0.0], [30.0, 0.0]]);
    let circle = crossed.circle([15.0, 0.0], 6.0);
    crossed.pin();
    for (name, curve, at) in [("line in a circle", level[0], [15.0, 0.0]), ("circle above a line", circle, [15.0, 6.0])]
    {
        cases.push(Case { name, drawing: Drawing(crossed.0.clone()), tool: SketchTool::Trim { curve, at } });
    }
    let mut cut = half_disc.copy();
    for x in [-6.0, 6.0] {
        let (_, ends) = cut.lines(&[[x, -5.0], [x, 25.0]]);
        cut.rule(ConstraintRule::Fixed { point: ends[0], at: [x, -5.0] });
        cut.rule(ConstraintRule::Fixed { point: ends[1], at: [x, 25.0] });
    }
    let bow = half_disc.curves[1];
    cases.push(Case { name: "bow", drawing: cut, tool: SketchTool::Trim { curve: bow, at: [0.0, 20.0] } });
    cases
}

/// The rules that came with the tool.
fn added<'a>(case: &'a Case, drawn: &'a [SketchConstraint]) -> impl Iterator<Item = &'a SketchConstraint> {
    drawn.iter().filter(|constraint| !case.drawing.0.constraints.contains(constraint))
}

#[test]
fn t_sktool_06_nothing_is_free_that_was_not_free_before() {
    for case in cases() {
        let Case { name, drawing, tool } = &case;
        assert!(free(&drawing.0).is_empty(), "{name} is held");
        let drawn = drawing.with(tool.clone()).sketch;
        assert!(free(&drawn).is_empty(), "{name}, {tool:?}: {:?}", free(&drawn));
    }
}

#[test]
fn t_sktool_06_every_rule_is_needed() {
    for case in cases() {
        let Case { name, drawing, tool } = &case;
        let drawn = drawing.with(tool.clone()).sketch;
        for rule in added(&case, &drawn.constraints) {
            let mut without = drawn.clone();
            without.constraints.retain(|constraint| constraint != rule);
            assert!(!free(&without).is_empty(), "{name}, {tool:?} does not need {:?}", rule.rule);
        }
    }
}

#[test]
fn t_sktool_06_a_size_can_be_half_as_large_again() {
    for case in cases() {
        let Case { name, drawing, tool } = &case;
        let drawn = drawing.with(tool.clone()).sketch;
        let sizes = added(&case, &drawn.constraints).filter_map(|constraint| match constraint.rule {
            ConstraintRule::Radius { value, .. } | ConstraintRule::Distance { value, .. } => {
                Some((constraint.id, value * 1.5))
            }
            _ => None,
        });
        let larger = resized(&drawn, &sizes.collect::<Vec<_>>());
        assert!(free(&larger).is_empty(), "{name}, {tool:?}");
        let points = drawing.0.entities.iter().filter(|entity| entity.geometry.points().is_empty());
        for point in points.filter(|point| geometry(&larger, point.id).is_some()) {
            near(gap(at(&larger, point.id), at(&drawing.0, point.id)), 0.0, "a point of the original has moved");
        }
    }
}
