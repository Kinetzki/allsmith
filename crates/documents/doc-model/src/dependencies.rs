//! What features, curves and constraints are built on.

use crate::{
    AxisRef, BodyId, BodyOperation, ConstraintRule, EntityId, Feature, FeatureId, FeatureKind, PlaneRef, ShapeRef,
    SketchGeometry,
};

impl ShapeRef {
    /// The features whose faces the shape consists of: one for a face, one or two for an edge.
    ///
    /// A face name is `<feature>/<role>`, where the role may hold further names in parentheses.
    /// An edge is named after its two faces, `<face>|<face>`. Empty when the name is neither.
    pub fn features(&self) -> Vec<FeatureId> {
        let mut depth = 0_i32;
        let faces = self.name.split(|c| {
            depth += i32::from(c == '(') - i32::from(c == ')');
            c == '|' && depth == 0
        });
        let creators = faces.map(|face| face.split_once('/')?.0.parse().ok().map(FeatureId));
        creators.collect::<Option<Vec<_>>>().unwrap_or_default()
    }
}

impl BodyOperation {
    pub fn target(&self) -> Option<BodyId> {
        match self {
            Self::NewBody => None,
            Self::Join { target } | Self::Cut { target } | Self::Intersect { target } => *target,
        }
    }
}

/// Whether `kind` adds bodies of its own instead of changing existing ones. A pattern or mirror
/// does what its source in `features` does.
pub fn creates_bodies(features: &[Feature], kind: &FeatureKind) -> bool {
    match kind {
        FeatureKind::Extrude { operation, .. }
        | FeatureKind::Revolve { operation, .. }
        | FeatureKind::Sweep { operation, .. }
        | FeatureKind::Loft { operation, .. } => *operation == BodyOperation::NewBody,
        FeatureKind::LinearPattern { source, .. }
        | FeatureKind::CircularPattern { source, .. }
        | FeatureKind::Mirror { source, .. } => {
            // Only plain features can be repeated, so this looks one step back at most.
            let source = features.iter().find(|feature| feature.id == *source).map(|feature| &feature.kind);
            let is_repeat = |kind: &FeatureKind| {
                matches!(
                    kind,
                    FeatureKind::LinearPattern { .. }
                        | FeatureKind::CircularPattern { .. }
                        | FeatureKind::Mirror { .. }
                )
            };
            source.is_some_and(|source| !is_repeat(source) && creates_bodies(features, source))
        }
        FeatureKind::Imported { .. } => true,
        FeatureKind::Sketch { .. }
        | FeatureKind::Fillet { .. }
        | FeatureKind::Chamfer { .. }
        | FeatureKind::Shell { .. }
        | FeatureKind::Hole { .. }
        | FeatureKind::Boolean { .. } => false,
    }
}

impl FeatureKind {
    /// Every feature this one names, in field order and possibly repeated.
    pub fn references(&self) -> Vec<FeatureId> {
        let mut found = Vec::new();
        match self {
            Self::Sketch { sketch } => found.extend(plane(&sketch.plane)),
            Self::Extrude { sketch, operation, .. } => {
                found.push(*sketch);
                found.extend(body(operation.target()));
            }
            Self::Revolve { sketch, axis: around, operation, .. } => {
                found.push(*sketch);
                found.extend(axis(around));
                found.extend(body(operation.target()));
            }
            Self::Sweep { profile, path, operation } => {
                found.extend([*profile, *path]);
                found.extend(body(operation.target()));
            }
            Self::Loft { profiles, operation, .. } => {
                found.extend(profiles);
                found.extend(body(operation.target()));
            }
            Self::Fillet { edges: shapes, .. }
            | Self::Chamfer { edges: shapes, .. }
            | Self::Shell { openings: shapes, .. } => found.extend(shapes.iter().flat_map(ShapeRef::features)),
            Self::Hole { sketch, target, .. } => {
                found.push(*sketch);
                found.extend(body(*target));
            }
            Self::LinearPattern { source, axis: along, .. } | Self::CircularPattern { source, axis: along, .. } => {
                found.push(*source);
                found.extend(axis(along));
            }
            Self::Mirror { source, plane: across } => {
                found.push(*source);
                found.extend(plane(across));
            }
            Self::Boolean { target, tools, .. } => {
                found.push(target.feature);
                found.extend(tools.iter().map(|tool| tool.feature));
            }
            Self::Imported { .. } => {}
        }
        found
    }
}

fn plane(plane: &PlaneRef) -> Vec<FeatureId> {
    match plane {
        PlaneRef::Face { face } => face.features(),
        PlaneRef::Xy { .. } | PlaneRef::Xz { .. } | PlaneRef::Yz { .. } => Vec::new(),
    }
}

fn axis(axis: &AxisRef) -> Vec<FeatureId> {
    match axis {
        AxisRef::X | AxisRef::Y | AxisRef::Z => Vec::new(),
        AxisRef::SketchLine { sketch, .. } => vec![*sketch],
        AxisRef::Edge { edge } => edge.features(),
    }
}

fn body(body: Option<BodyId>) -> Option<FeatureId> {
    body.map(|body| body.feature)
}

impl SketchGeometry {
    /// The point entities that a curve is drawn through or around.
    pub fn points(&self) -> Vec<EntityId> {
        match *self {
            Self::Point { .. } => Vec::new(),
            Self::Line { start, end } => vec![start, end],
            Self::Arc { center, start, end } => vec![center, start, end],
            Self::Circle { center, .. } => vec![center],
        }
    }
}

impl ConstraintRule {
    pub fn entities(&self) -> Vec<EntityId> {
        match *self {
            Self::Coincident { a, b }
            | Self::Parallel { a, b }
            | Self::Perpendicular { a, b }
            | Self::Tangent { a, b }
            | Self::Equal { a, b }
            | Self::Distance { a, b, .. }
            | Self::HorizontalDistance { a, b, .. }
            | Self::VerticalDistance { a, b, .. }
            | Self::Angle { a, b, .. } => vec![a, b],
            Self::PointOn { point: a, curve: b } | Self::Midpoint { point: a, line: b } => vec![a, b],
            Self::Horizontal { line: a }
            | Self::Vertical { line: a }
            | Self::Radius { curve: a, .. }
            | Self::Fixed { point: a, .. } => vec![a],
            Self::Symmetric { a, b, line } => vec![a, b, line],
        }
    }
}
