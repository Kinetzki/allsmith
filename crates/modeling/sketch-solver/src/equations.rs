//! Translates rules into `kcl-ezpz` constraints.
//!
//! Several rules have more than one solution, such as the two sides of a line a circle can
//! touch. The equation asks for one of them, by default the side the geometry starts on.

use std::{collections::BTreeMap, iter::successors};

use allsmith_doc_model::{EntityId, Point2};
use kcl_ezpz::{
    Constraint, ConstraintRequest, Id,
    datatypes::{
        Angle, AngleKind,
        inputs::{DatumCircle, DatumDistance, DatumLineSegment, DatumPoint},
    },
};

use crate::{
    clusters::Cluster,
    drawn::Shape,
    rules::{Line, Round, Rule},
};

/// Numbers the unknowns: X and Y of every point, then every radius.
pub(crate) struct Unknowns {
    points: BTreeMap<EntityId, DatumPoint>,
    radii: BTreeMap<EntityId, DatumDistance>,
}

impl Unknowns {
    pub fn of(cluster: &Cluster) -> Self {
        let mut ids = successors(Some(0), |id: &Id| Some(id + 1));
        let mut next = || ids.next().unwrap_or_default();
        Self {
            points: cluster.points.iter().map(|id| (*id, DatumPoint::new_xy(next(), next()))).collect(),
            radii: cluster.radii.iter().map(|id| (*id, DatumDistance::new(next()))).collect(),
        }
    }

    pub fn guesses(&self, shape: &Shape) -> Vec<(Id, f64)> {
        let points = self.points.iter().flat_map(|(id, datum)| {
            let [x, y] = shape.points[id];
            [(datum.x_id, x), (datum.y_id, y)]
        });
        let radii = self.radii.iter().map(|(id, datum)| (datum.id, shape.radii[id]));
        points.chain(radii).collect()
    }

    pub fn shape(&self, values: &[f64]) -> Shape {
        let value = |id: Id| values[id as usize];
        Shape {
            points: self.points.iter().map(|(id, datum)| (*id, [value(datum.x_id), value(datum.y_id)])).collect(),
            radii: self.radii.iter().map(|(id, datum)| (*id, value(datum.id))).collect(),
        }
    }

    /// The points and radii that the numbered unknowns belong to.
    pub fn owners(&self, unknowns: &[Id]) -> Vec<EntityId> {
        let points =
            self.points.iter().filter(|(_, datum)| unknowns.contains(&datum.x_id) || unknowns.contains(&datum.y_id));
        let radii = self.radii.iter().filter(|(_, datum)| unknowns.contains(&datum.id));
        points.map(|(id, _)| *id).chain(radii.map(|(id, _)| *id)).collect()
    }

    fn line(&self, [start, end]: Line) -> DatumLineSegment {
        DatumLineSegment::new(self.points[&start], self.points[&end])
    }

    fn circle(&self, round: Round) -> DatumCircle {
        DatumCircle { center: self.points[&round.center], radius: self.radii[&round.id] }
    }

    /// Equations that hold points and radii where they are: X, Y and radii.
    pub fn pins(&self, at: &Shape, held: &[EntityId]) -> [Vec<ConstraintRequest>; 3] {
        let pin = |id, value| ConstraintRequest::highest_priority(Constraint::Fixed(id, value));
        let mut pins = [Vec::new(), Vec::new(), Vec::new()];
        for id in held {
            if let Some(datum) = self.points.get(id) {
                pins[0].push(pin(datum.x_id, at.points[id][0]));
                pins[1].push(pin(datum.y_id, at.points[id][1]));
            }
            if let Some(datum) = self.radii.get(id) {
                pins[2].push(pin(datum.id, at.radii[id]));
            }
        }
        pins
    }

    /// `other_side` asks for the side the geometry does not start on.
    pub fn equations(&self, rule: Rule, start: &Shape, other_side: bool) -> Vec<ConstraintRequest> {
        let point = |id| self.points[&id];
        let direction = |[from, to]: Line| direction(start, from, to);
        let at_angle = |a, b, degrees| {
            Constraint::LinesAtAngle(self.line(a), self.line(b), AngleKind::Other(Angle::from_degrees(degrees)))
        };
        let either_way =
            |a, b, forward, backward, same_way: bool| at_angle(a, b, if same_way { forward } else { backward });
        let is_positive = |value: f64| (value >= 0.0) != other_side;
        let parallel = |a, b| either_way(a, b, 0.0, 180.0, is_positive(dot(direction(a), direction(b))));
        let perpendicular = |a, b| either_way(a, b, 90.0, -90.0, is_positive(cross(direction(a), direction(b))));
        let is_left = |id, line: Line| is_positive(cross(direction(line), direction([line[0], id])));

        let constraints = match rule {
            Rule::Coincident(a, b) => vec![Constraint::PointsCoincident(point(a), point(b))],
            Rule::OnLine(id, line) => vec![Constraint::PointLineDistance(point(id), self.line(line), 0.0)],
            Rule::OnRound(id, round) => {
                vec![Constraint::DistanceVar(point(round.center), point(id), self.radii[&round.id])]
            }
            Rule::Horizontal(line) => vec![Constraint::Horizontal(self.line(line))],
            Rule::Vertical(line) => vec![Constraint::Vertical(self.line(line))],
            Rule::Parallel(a, b) => vec![parallel(a, b)],
            Rule::Perpendicular(a, b) => vec![perpendicular(a, b)],
            // The library wants the centre on the left of the line.
            Rule::LineTangent([p, q], round) => {
                let line = if is_left(round.center, [p, q]) { [p, q] } else { [q, p] };
                vec![Constraint::LineTangentToCircle(self.line(line), self.circle(round))]
            }
            Rule::LineTangentAt(line, round, contact) => vec![perpendicular(line, [round.center, contact])],
            Rule::RoundTangent(a, b) => vec![Constraint::CircleTangentToCircle(self.circle(a), self.circle(b))],
            Rule::RoundTangentAt(a, on_a, b, on_b) => vec![parallel([a.center, on_a], [b.center, on_b])],
            Rule::EqualLength(a, b) => vec![Constraint::LinesEqualLength(self.line(a), self.line(b))],
            Rule::EqualRadius(a, b) => vec![Constraint::ScalarEqual(self.radii[&a.id].id, self.radii[&b.id].id)],
            Rule::Distance(a, b, value) => vec![Constraint::Distance(point(a), point(b), value)],
            // The library's distance is positive on the left of the line.
            Rule::LineDistance(id, line, value) => {
                let signed = if is_left(id, line) { value } else { -value };
                vec![Constraint::PointLineDistance(point(id), self.line(line), signed)]
            }
            // The library measures from the second point to the first.
            Rule::HorizontalDistance(a, b, value) => vec![Constraint::HorizontalDistance(point(b), point(a), value)],
            Rule::VerticalDistance(a, b, value) => vec![Constraint::VerticalDistance(point(b), point(a), value)],
            Rule::Radius(round, value) => vec![Constraint::Fixed(self.radii[&round.id].id, value)],
            Rule::Angle(a, b, degrees) => vec![at_angle(a, b, degrees % 360.0)],
            Rule::Midpoint(id, line) => vec![Constraint::Midpoint(self.line(line), point(id))],
            Rule::Symmetric(a, b, line) => vec![Constraint::Symmetric(self.line(line), point(a), point(b))],
            Rule::Fixed(id, [x, y]) => {
                let DatumPoint { x_id, y_id } = point(id);
                vec![Constraint::Fixed(x_id, x), Constraint::Fixed(y_id, y)]
            }
        };
        constraints.into_iter().map(ConstraintRequest::highest_priority).collect()
    }
}

pub(crate) fn direction(shape: &Shape, from: EntityId, to: EntityId) -> Point2 {
    let (from, to) = (shape.points[&from], shape.points[&to]);
    [to[0] - from[0], to[1] - from[1]]
}

pub(crate) fn dot(a: Point2, b: Point2) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

pub(crate) fn cross(a: Point2, b: Point2) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
