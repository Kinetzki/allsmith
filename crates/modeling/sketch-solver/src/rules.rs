//! Constraints with their lines and circles resolved to points and radii.

use allsmith_doc_model::{ConstraintId, ConstraintRule, EntityId, Point2, Sketch};

use crate::{SketchError, drawn::Drawn};

pub(crate) type Line = [EntityId; 2];

/// A circle or arc. `id` is the key of its radius.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Round {
    pub id: EntityId,
    pub center: EntityId,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Rule {
    Coincident(EntityId, EntityId),
    OnLine(EntityId, Line),
    OnRound(EntityId, Round),
    Horizontal(Line),
    Vertical(Line),
    Parallel(Line, Line),
    Perpendicular(Line, Line),
    LineTangent(Line, Round),
    /// Tangent where the line meets the circle at a known point.
    LineTangentAt(Line, Round, EntityId),
    RoundTangent(Round, Round),
    /// Tangent at a point known to be on both, given once for each.
    RoundTangentAt(Round, EntityId, Round, EntityId),
    EqualLength(Line, Line),
    EqualRadius(Round, Round),
    Distance(EntityId, EntityId, f64),
    LineDistance(EntityId, Line, f64),
    /// Signed distance from the first to the second point along X or Y.
    HorizontalDistance(EntityId, EntityId, f64),
    VerticalDistance(EntityId, EntityId, f64),
    Radius(Round, f64),
    Angle(Line, Line, f64),
    Midpoint(EntityId, Line),
    Symmetric(EntityId, EntityId, Line),
    Fixed(EntityId, Point2),
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct SourcedRule {
    /// `None` for what the geometry itself demands, such as both arc ends having one radius.
    pub source: Option<ConstraintId>,
    pub rule: Rule,
}

pub(crate) fn read(sketch: &Sketch, drawn: &Drawn) -> Result<Vec<SourcedRule>, SketchError> {
    let mut rules = Vec::new();
    for (id, round) in &drawn.rounds {
        for end in round.ends.into_iter().flatten() {
            let rule = Rule::OnRound(end, Round { id: *id, center: round.center });
            rules.push(SourcedRule { source: None, rule });
        }
    }
    for constraint in &sketch.constraints {
        rules.push(SourcedRule { source: Some(constraint.id), rule: resolve(&constraint.rule, drawn)? });
    }
    Ok(rules)
}

fn resolve(rule: &ConstraintRule, drawn: &Drawn) -> Result<Rule, SketchError> {
    let point = |id| drawn.point(id).map(|_| id);
    let line = |id| drawn.line(id);
    let round = |id| drawn.round(id);
    let is_line = |id| drawn.lines.contains_key(&id);
    Ok(match *rule {
        ConstraintRule::Coincident { a, b } => Rule::Coincident(point(a)?, point(b)?),
        ConstraintRule::PointOn { point: on, curve } if is_line(curve) => Rule::OnLine(point(on)?, line(curve)?),
        ConstraintRule::PointOn { point: on, curve } => Rule::OnRound(point(on)?, round(curve)?),
        ConstraintRule::Horizontal { line: a } => Rule::Horizontal(line(a)?),
        ConstraintRule::Vertical { line: a } => Rule::Vertical(line(a)?),
        ConstraintRule::Parallel { a, b } => Rule::Parallel(line(a)?, line(b)?),
        ConstraintRule::Perpendicular { a, b } => Rule::Perpendicular(line(a)?, line(b)?),
        ConstraintRule::Tangent { a, b } if is_line(a) => Rule::LineTangent(line(a)?, round(b)?),
        ConstraintRule::Tangent { a, b } if is_line(b) => Rule::LineTangent(line(b)?, round(a)?),
        ConstraintRule::Tangent { a, b } => Rule::RoundTangent(round(a)?, round(b)?),
        ConstraintRule::Equal { a, b } if is_line(a) => Rule::EqualLength(line(a)?, line(b)?),
        ConstraintRule::Equal { a, b } => Rule::EqualRadius(round(a)?, round(b)?),
        ConstraintRule::Distance { a, b, value } if is_line(a) => Rule::LineDistance(point(b)?, line(a)?, value),
        ConstraintRule::Distance { a, b, value } if is_line(b) => Rule::LineDistance(point(a)?, line(b)?, value),
        ConstraintRule::Distance { a, b, value } => Rule::Distance(point(a)?, point(b)?, value),
        ConstraintRule::HorizontalDistance { a, b, value } => Rule::HorizontalDistance(point(a)?, point(b)?, value),
        ConstraintRule::VerticalDistance { a, b, value } => Rule::VerticalDistance(point(a)?, point(b)?, value),
        ConstraintRule::Radius { curve, value } => Rule::Radius(round(curve)?, value),
        ConstraintRule::Diameter { curve, value } => Rule::Radius(round(curve)?, value / 2.0),
        ConstraintRule::Angle { a, b, degrees } => Rule::Angle(line(a)?, line(b)?, degrees),
        ConstraintRule::Midpoint { point: middle, line: a } => Rule::Midpoint(point(middle)?, line(a)?),
        ConstraintRule::Symmetric { a, b, line: axis } => Rule::Symmetric(point(a)?, point(b)?, line(axis)?),
        ConstraintRule::Fixed { point: fixed, at } => Rule::Fixed(point(fixed)?, at),
    })
}

impl Rule {
    /// The points and radii that the rule ties together.
    pub fn unknowns(&self) -> Vec<EntityId> {
        match *self {
            Self::Coincident(a, b)
            | Self::Distance(a, b, _)
            | Self::HorizontalDistance(a, b, _)
            | Self::VerticalDistance(a, b, _) => vec![a, b],
            Self::OnLine(point, [p, q]) | Self::LineDistance(point, [p, q], _) | Self::Midpoint(point, [p, q]) => {
                vec![point, p, q]
            }
            Self::OnRound(point, round) => vec![point, round.id, round.center],
            Self::Horizontal([p, q]) | Self::Vertical([p, q]) => vec![p, q],
            Self::Parallel([a, b], [c, d])
            | Self::Perpendicular([a, b], [c, d])
            | Self::EqualLength([a, b], [c, d])
            | Self::Angle([a, b], [c, d], _)
            | Self::Symmetric(a, b, [c, d]) => vec![a, b, c, d],
            Self::LineTangent([p, q], round) => vec![p, q, round.id, round.center],
            Self::LineTangentAt([p, q], round, contact) => vec![p, q, round.id, round.center, contact],
            Self::RoundTangent(a, b) => vec![a.id, a.center, b.id, b.center],
            Self::RoundTangentAt(a, on_a, b, on_b) => vec![a.id, a.center, on_a, b.id, b.center, on_b],
            Self::EqualRadius(a, b) => vec![a.id, b.id],
            Self::Radius(round, _) => vec![round.id],
            Self::Fixed(point, _) => vec![point],
        }
    }

    /// Whether the rule can be obeyed in two ways between which no small movement leads.
    pub fn has_two_sides(&self) -> bool {
        matches!(
            self,
            Self::Parallel(..)
                | Self::Perpendicular(..)
                | Self::LineTangent(..)
                | Self::LineTangentAt(..)
                | Self::RoundTangentAt(..)
                | Self::LineDistance(..)
        )
    }

    /// Pairs of points that must not start in the same place, or the solver has no direction to move in.
    pub fn spans(&self) -> Vec<[EntityId; 2]> {
        match *self {
            Self::Distance(a, b, _) => vec![[a, b]],
            Self::OnRound(point, round) => vec![[round.center, point]],
            Self::RoundTangent(a, b) => vec![[a.center, b.center]],
            Self::RoundTangentAt(a, on_a, b, on_b) => vec![[a.center, on_a], [b.center, on_b]],
            Self::LineTangentAt(line, round, contact) => vec![line, [round.center, contact]],
            Self::OnLine(_, line)
            | Self::LineDistance(_, line, _)
            | Self::Horizontal(line)
            | Self::Vertical(line)
            | Self::LineTangent(line, _)
            | Self::Symmetric(_, _, line) => vec![line],
            Self::Parallel(a, b) | Self::Perpendicular(a, b) | Self::EqualLength(a, b) | Self::Angle(a, b, _) => {
                vec![a, b]
            }
            Self::Coincident(..)
            | Self::EqualRadius(..)
            | Self::HorizontalDistance(..)
            | Self::VerticalDistance(..)
            | Self::Radius(..)
            | Self::Midpoint(..)
            | Self::Fixed(..) => Vec::new(),
        }
    }
}
