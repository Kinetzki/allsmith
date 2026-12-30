//! What features, curves and constraints are built on.

use std::collections::BTreeMap;

use crate::{
    AxisRef, BasePlane, BodyId, BodyMotion, BodyOperation, ConstraintRule, EntityId, ExtrudeEnd, Feature, FeatureId,
    FeatureKind, KeptHalves, PlaneRef, ShapeRef, SketchGeometry,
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
/// does if one of its sources in `features` does.
pub fn creates_bodies(features: &[Feature], kind: &FeatureKind) -> bool {
    match kind {
        FeatureKind::Extrude { operation, .. }
        | FeatureKind::Revolve { operation, .. }
        | FeatureKind::Sweep { operation, .. }
        | FeatureKind::Loft { operation, .. }
        | FeatureKind::Text { operation, .. } => *operation == BodyOperation::NewBody,
        FeatureKind::LinearPattern { source, .. }
        | FeatureKind::CircularPattern { source, .. }
        | FeatureKind::Mirror { source, .. } => {
            // Only plain features can be repeated, so this looks one step back at most.
            let mut sources =
                features.iter().filter(|feature| source.contains(&feature.id)).map(|feature| &feature.kind);
            let is_repeat = |kind: &FeatureKind| {
                matches!(
                    kind,
                    FeatureKind::LinearPattern { .. }
                        | FeatureKind::CircularPattern { .. }
                        | FeatureKind::Mirror { .. }
                )
            };
            sources.any(|source| !is_repeat(source) && creates_bodies(features, source))
        }
        FeatureKind::MoveBodies { copies, .. } => *copies > 0,
        FeatureKind::SplitBody { keep, .. } => *keep == KeptHalves::Both,
        FeatureKind::Imported { .. } => true,
        FeatureKind::Sketch { .. }
        | FeatureKind::Fillet { .. }
        | FeatureKind::Chamfer { .. }
        | FeatureKind::Shell { .. }
        | FeatureKind::Hole { .. }
        | FeatureKind::Thread { .. }
        | FeatureKind::Boolean { .. } => false,
    }
}

/// Every feature that the one at `index` is built on, possibly repeated. Also those that decide which body it changes.
pub fn needs(features: &[Feature], index: usize) -> Vec<FeatureId> {
    let mut needed = features[index].kind.references();
    if takes_latest_body(&features[index].kind) {
        needed.extend(behind_latest_body(&features[..index]));
    }
    needed
}

/// Without a named target the worker takes the latest body that is left. Patterns and mirrors
/// work on the body that their source found.
fn takes_latest_body(kind: &FeatureKind) -> bool {
    match kind {
        FeatureKind::Extrude { operation, .. }
        | FeatureKind::Revolve { operation, .. }
        | FeatureKind::Sweep { operation, .. }
        | FeatureKind::Loft { operation, .. }
        | FeatureKind::Text { operation, .. } => *operation != BodyOperation::NewBody && operation.target().is_none(),
        FeatureKind::Hole { target, .. } => target.is_none(),
        _ => false,
    }
}

/// The features that decide which body is the latest. Without one of them, another body would
/// be changed by mistake.
///
/// Only the worker knows how many bodies a feature makes, so one that lost any of them to a
/// boolean counts as used up.
fn behind_latest_body(earlier: &[Feature]) -> Vec<FeatureId> {
    let mut needed = Vec::new();
    let mut used_by = BTreeMap::<FeatureId, Vec<FeatureId>>::new();
    for feature in earlier.iter().rev() {
        if let FeatureKind::Boolean { tools, .. } = &feature.kind {
            for tool in tools {
                used_by.entry(tool.feature).or_default().push(feature.id);
            }
        } else if creates_bodies(earlier, &feature.kind) {
            let Some(booleans) = used_by.remove(&feature.id) else {
                needed.push(feature.id);
                break;
            };
            needed.extend(booleans);
        }
    }
    needed
}

impl FeatureKind {
    /// Every feature this one names, in field order and possibly repeated.
    pub fn references(&self) -> Vec<FeatureId> {
        let mut found = Vec::new();
        match self {
            Self::Sketch { sketch } => {
                found.extend(plane(&sketch.plane));
                found.extend(sketch.followers().flat_map(|(_, edge)| edge.features()));
            }
            Self::Extrude { sketch, until, operation, .. } => {
                found.push(*sketch);
                if let Some(ExtrudeEnd::Face { face, .. }) = until {
                    found.extend(face.features());
                }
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
            Self::Fillet { edges: shapes, .. } | Self::Shell { openings: shapes, .. } => {
                found.extend(shapes.iter().flat_map(ShapeRef::features));
            }
            Self::Chamfer { edges, second, .. } => {
                let on = second.iter().map(|second| &second.on);
                found.extend(edges.iter().chain(on).flat_map(ShapeRef::features));
            }
            Self::Hole { sketch, target, .. } => {
                found.push(*sketch);
                found.extend(body(*target));
            }
            Self::Text { plane: on, operation, .. } => {
                found.extend(plane(on));
                found.extend(body(operation.target()));
            }
            Self::Thread { face, .. } => found.extend(face.features()),
            Self::LinearPattern { source, axis: along, second, .. } => {
                found.extend(source);
                found.extend([along].into_iter().chain(second.iter().map(|second| &second.axis)).flat_map(axis));
            }
            Self::CircularPattern { source, axis: around, .. } => {
                found.extend(source);
                found.extend(axis(around));
            }
            Self::Mirror { source, plane: across } => {
                found.extend(source);
                found.extend(plane(across));
            }
            Self::MoveBodies { bodies, motion, .. } => {
                found.extend(bodies.iter().map(|body| body.feature));
                found.extend(match motion {
                    BodyMotion::Move { .. } | BodyMotion::Scale { .. } => Vec::new(),
                    BodyMotion::Turn { axis: around, .. } => axis(around),
                    BodyMotion::Mirror { plane: across } => plane(across),
                });
            }
            Self::SplitBody { body, plane: along, .. } => {
                found.push(body.feature);
                found.extend(plane(along));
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
        PlaneRef::Xy { .. } | PlaneRef::Xz { .. } | PlaneRef::Yz { .. } => Vec::new(),
        PlaneRef::Face { face, .. } => face.features(),
        PlaneRef::Middle { first, second, .. } => [first, second].into_iter().flat_map(ShapeRef::features).collect(),
        PlaneRef::Turned { from, around, .. } => {
            let mut found = match from {
                BasePlane::Xy {} | BasePlane::Xz {} | BasePlane::Yz {} => Vec::new(),
                BasePlane::Face { face } => face.features(),
            };
            found.extend(axis(around));
            found
        }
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
            | Self::Diameter { curve: a, .. }
            | Self::Fixed { point: a, .. } => vec![a],
            Self::Symmetric { a, b, line } => vec![a, b, line],
        }
    }
}
