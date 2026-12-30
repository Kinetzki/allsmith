//! What is drawn for a case, with the places that things have on the board.

use std::collections::BTreeSet;

use allsmith_doc_model::{ConstraintId, ConstraintRule, EntityId, Point2, SketchGeometry};
use allsmith_sketch_outline::{
    Curve, Loop, Region, SAME_POINT, Segment,
    points::{cross, distance, moved, way},
};
use allsmith_sketch_tools::{SketchTool, ToolError, draw, outline_offset};

use super::Drawing;
use crate::size::Size;

impl Drawing {
    /// Seen from above. The origin only helps to find one's way there.
    pub fn on_board(height: Size) -> Self {
        let mut drawing = Self::at(height.value);
        drawing.height = height.formula;
        drawing.set_construction(drawing.origin);
        drawing
    }

    /// Lines around an outline, each at its distance and with its radius for corners that point outwards. The outline
    /// itself becomes construction.
    pub fn around(mut self, outline: &Loop, lines: &[(Size, Option<Size>)]) -> Result<Self, ToolError> {
        let originals = self.held(outline);
        for (distance, corner) in lines {
            let offset = SketchTool::Offset { curves: originals.clone(), distance: distance.value, closed: false };
            let known = self.sketch.entities.len();
            self.sized(&offset, distance)?;
            let Some(corner) = corner else { continue };
            for place in outer_corners(&outline_offset(outline, distance.value)?) {
                let Some(point) = self.point_at(place, known) else { continue };
                match self.sized(&SketchTool::RoundCorner { point, radius: corner.value }, corner) {
                    // A corner between short sides stays sharp.
                    Ok(()) | Err(ToolError::TooLarge { .. }) => {}
                    Err(error) => return Err(error),
                }
            }
        }
        originals.into_iter().for_each(|curve| self.set_construction(curve));
        Ok(self)
    }

    /// Round ones, each with its place and diameter.
    pub fn circles(mut self, circles: impl IntoIterator<Item = (Point2, f64)>) -> Self {
        for (at, diameter) in circles {
            let center = self.fixed(at);
            self.round(center, diameter);
        }
        self
    }

    /// Places to drill.
    pub fn points(mut self, places: impl IntoIterator<Item = Point2>) -> Self {
        for at in places {
            self.fixed(at);
        }
        self
    }

    pub fn polygon(mut self, corners: [Point2; 4]) -> Self {
        let corners = corners.map(|at| self.fixed(at));
        for (start, end) in corners.into_iter().zip(corners.into_iter().cycle().skip(1)) {
            self.line(start, end);
        }
        self
    }

    /// A rectangle that begins at a place and goes straight ahead from there, equally wide on both sides.
    pub fn ahead(mut self, from: Point2, ahead: Point2, width: &Size, length: &Size) -> Self {
        let to_left = [-ahead[1], ahead[0]];
        let end = moved(from, ahead, length.value);
        let [start, target] = [from, end].map(|at| self.fixed(at));
        let axis = self.line(start, target);
        self.set_construction(axis);
        let half = width.value / 2.0;
        let corners = [(from, -half), (end, -half), (end, half), (from, half)];
        let [near_right, far_right, far_left, near_left] =
            corners.map(|(at, aside)| self.point(moved(at, to_left, aside)));
        let right = self.line(near_right, far_right);
        self.line(far_right, far_left);
        self.line(far_left, near_left);
        let near = self.line(near_left, near_right);
        self.rule(ConstraintRule::PointOn { point: start, curve: near });
        self.rule(ConstraintRule::Symmetric { a: near_left, b: near_right, line: axis });
        self.rule(ConstraintRule::Symmetric { a: far_left, b: far_right, line: axis });
        self.rule(ConstraintRule::Parallel { a: right, b: axis });
        self.measure(ConstraintRule::Distance { a: near_left, b: near_right, value: width.value }, width);
        self.measure(ConstraintRule::Distance { a: near_right, b: far_right, value: length.value }, length);
        self
    }

    fn fixed(&mut self, at: Point2) -> EntityId {
        let point = self.point(at);
        self.rule(ConstraintRule::Fixed { point, at });
        point
    }

    /// Draws an outline where it is, and holds it there.
    fn held(&mut self, outline: &Loop) -> Vec<EntityId> {
        let Loop { curves } = Region::new(outline, &[]).edge;
        if let [curve] = &curves[..] {
            let center = self.fixed(curve.segment.center);
            return vec![self.round(center, 2.0 * curve.segment.radius)];
        }
        let corners: Vec<EntityId> = curves.iter().map(|curve| self.fixed(curve.segment.start)).collect();
        let next = corners.iter().cycle().skip(1);
        let ends = corners.iter().zip(next).map(|(start, end)| [*start, *end]);
        curves.iter().zip(ends).map(|(curve, ends)| self.held_curve(&curve.segment, ends)).collect()
    }

    fn held_curve(&mut self, segment: &Segment, [start, end]: [EntityId; 2]) -> EntityId {
        if segment.radius == 0.0 {
            return self.line(start, end);
        }
        let center = self.point(segment.center);
        // Its ends leave the centre one way to go, which is square to the line between them.
        let [[along, up], [x, y]] = [segment.end, segment.center].map(|place| way(segment.start, place));
        self.rule(if up.abs() > along.abs() {
            ConstraintRule::HorizontalDistance { a: start, b: center, value: x }
        } else {
            ConstraintRule::VerticalDistance { a: start, b: center, value: y }
        });
        let (start, end) = if segment.clockwise { (end, start) } else { (start, end) };
        self.add(SketchGeometry::Arc { center, start, end })
    }

    /// The first one after what is `known`. The centre of an arc can lie where a line that is drawn later has a corner.
    fn point_at(&self, place: Point2, known: usize) -> Option<EntityId> {
        let is_there = |geometry: &SketchGeometry| matches!(geometry, SketchGeometry::Point { at } if distance(*at, place) < SAME_POINT);
        self.sketch.entities[known..].iter().find(|entity| is_there(&entity.geometry)).map(|entity| entity.id)
    }

    /// Uses a tool whose one size follows a formula.
    fn sized(&mut self, tool: &SketchTool, size: &Size) -> Result<(), ToolError> {
        let known: BTreeSet<ConstraintId> = self.sketch.constraints.iter().map(|constraint| constraint.id).collect();
        self.sketch = draw(&self.sketch, tool)?.sketch;
        for constraint in &mut self.sketch.constraints {
            if !known.contains(&constraint.id) && matches!(constraint.rule, ConstraintRule::Radius { .. }) {
                constraint.formula.clone_from(&size.formula);
            }
        }
        Ok(())
    }
}

/// Where a line that runs counter-clockwise has corners that point outwards.
fn outer_corners(line: &Loop) -> Vec<Point2> {
    let next = line.curves.iter().cycle().skip(1);
    let is_outer = |(before, after): &(&Curve, &Curve)| {
        let back = before.reversed().segment.direction();
        cross(after.segment.direction(), back) > 1e-4
    };
    line.curves.iter().zip(next).filter(is_outer).map(|(_, after)| after.segment.start).collect()
}
