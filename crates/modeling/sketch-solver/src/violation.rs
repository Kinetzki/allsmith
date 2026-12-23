//! Measures how far geometry is from obeying a rule, independently of the solver's equations.

use allsmith_doc_model::{EntityId, Point2};

use crate::{
    drawn::{Shape, distance},
    equations::{cross, direction, dot},
    rules::{Line, Round, Rule},
};

/// Millimetres.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Tolerance {
    pub distance: f64,
    /// A line or radius no longer than this counts as shrunk to a point.
    pub collapsed: f64,
}

pub(crate) struct Measured<'a> {
    pub shape: &'a Shape,
    pub tolerance: Tolerance,
}

impl Measured<'_> {
    pub fn is_broken(&self, rule: Rule) -> bool {
        let violation = self.violation(rule);
        violation.is_nan() || violation > self.tolerance.distance
    }

    /// Millimetres, or infinity when the geometry collapsed and the rule has no meaning.
    pub fn violation(&self, rule: Rule) -> f64 {
        self.measure(rule).map_or(f64::INFINITY, f64::abs)
    }

    fn measure(&self, rule: Rule) -> Option<f64> {
        let gap = |a, b| distance(self.at(a), self.at(b));
        Some(match rule {
            Rule::Coincident(a, b) => gap(a, b),
            Rule::OnLine(point, line) => self.offset(point, line)?,
            Rule::OnRound(point, round) => gap(round.center, point) - self.radius(round)?,
            Rule::Horizontal(line) => self.length(line).map(|_| self.along(line)[1])?,
            Rule::Vertical(line) => self.length(line).map(|_| self.along(line)[0])?,
            Rule::Parallel(a, b) => cross(self.unit(a)?, self.unit(b)?) * self.length(b)?,
            Rule::Perpendicular(a, b) => dot(self.unit(a)?, self.unit(b)?) * self.length(b)?,
            Rule::LineTangent(line, round) => self.offset(round.center, line)?.abs() - self.radius(round)?,
            Rule::LineTangentAt(line, round, contact) => {
                self.radius(round)?;
                dot(self.unit(line)?, self.along([round.center, contact]))
            }
            Rule::RoundTangent(a, b) => {
                let (between, a, b) = (self.length([a.center, b.center])?, self.radius(a)?, self.radius(b)?);
                let (outside, inside) = (between - (a + b), between - (a - b).abs());
                if outside.abs() < inside.abs() { outside } else { inside }
            }
            Rule::RoundTangentAt(a, on_a, b, on_b) => {
                self.length([a.center, b.center])?;
                cross(self.unit([a.center, on_a])?, self.along([b.center, on_b]))
            }
            Rule::EqualLength(a, b) => self.length(a)? - self.length(b)?,
            Rule::EqualRadius(a, b) => self.radius(a)? - self.radius(b)?,
            Rule::Distance(a, b, value) => gap(a, b) - value,
            Rule::LineDistance(point, line, value) => self.offset(point, line)?.abs() - value,
            Rule::HorizontalDistance(a, b, value) => self.along([a, b])[0] - value,
            Rule::VerticalDistance(a, b, value) => self.along([a, b])[1] - value,
            Rule::Radius(round, value) => self.radius(round)? - value,
            Rule::Angle(a, b, degrees) => {
                let (sine, cosine) = degrees.to_radians().sin_cos();
                let [x, y] = self.unit(a)?;
                let wanted = [x * cosine - y * sine, x * sine + y * cosine];
                let [x, y] = self.unit(b)?;
                (x - wanted[0]).hypot(y - wanted[1]) * self.length(b)?
            }
            Rule::Midpoint(point, [p, q]) => {
                let ([px, py], [qx, qy]) = (self.at(p), self.at(q));
                distance(self.at(point), [(px + qx) / 2.0, (py + qy) / 2.0])
            }
            Rule::Symmetric(a, b, line) => {
                let [x, y] = self.unit(line)?;
                let side = self.offset(a, line)?;
                let [ax, ay] = self.at(a);
                distance([ax + 2.0 * side * y, ay - 2.0 * side * x], self.at(b))
            }
            Rule::Fixed(point, at) => distance(self.at(point), at),
        })
    }

    fn at(&self, point: EntityId) -> Point2 {
        self.shape.points[&point]
    }

    fn along(&self, [from, to]: Line) -> Point2 {
        direction(self.shape, from, to)
    }

    fn length(&self, line: Line) -> Option<f64> {
        let [x, y] = self.along(line);
        Some(x.hypot(y)).filter(|length| *length > self.tolerance.collapsed)
    }

    fn unit(&self, line: Line) -> Option<Point2> {
        let length = self.length(line)?;
        Some(self.along(line).map(|value| value / length))
    }

    fn radius(&self, round: Round) -> Option<f64> {
        Some(self.shape.radii[&round.id]).filter(|radius| *radius > self.tolerance.collapsed)
    }

    /// Distance of a point from the endless line, positive on its left.
    fn offset(&self, point: EntityId, line: Line) -> Option<f64> {
        Some(cross(self.unit(line)?, self.along([line[0], point])))
    }
}
