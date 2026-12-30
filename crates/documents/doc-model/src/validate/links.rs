//! References from one feature to earlier ones.

use super::values::{Check, coordinate, ensure, invalid, shape_ref};
use crate::{
    AxisRef, BasePlane, BodyId, BodyOperation, DocError, Feature, FeatureId, FeatureKind, PlaneRef, ShapeKind,
    ShapeRef, SketchGeometry, creates_bodies, lookup,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Links {
    /// New input must name things that exist and fit.
    Live,
    /// Stored documents may name things that were deleted or changed since.
    MayBeBroken,
}

/// The features around position `at`. Only those before it may be referred to.
#[derive(Clone, Copy)]
pub(crate) struct Scope<'a> {
    pub features: &'a [Feature],
    pub at: usize,
    pub links: Links,
}

impl<'a> Scope<'a> {
    /// The feature when it can be inspected, which for broken links it cannot.
    pub fn earlier(&self, field: &str, id: FeatureId) -> Result<Option<&'a Feature>, DocError> {
        match self.features.iter().position(|feature| feature.id == id) {
            Some(index) if index >= self.at => Err(invalid(field, "must refer to an earlier feature")),
            Some(index) => Ok((self.links == Links::Live).then_some(&self.features[index])),
            None if self.links == Links::MayBeBroken => Ok(None),
            None => Err(lookup::not_found::<Feature>(id)),
        }
    }

    pub fn sketch(&self, field: &str, id: FeatureId) -> Check {
        self.expect(field, id, "must be a sketch", |kind| matches!(kind, FeatureKind::Sketch { .. }))
    }

    pub fn repeatable(&self, field: &str, id: FeatureId) -> Check {
        self.expect(field, id, "must be an extrude, revolve, sweep, loft, hole or text", |kind| {
            matches!(
                kind,
                FeatureKind::Extrude { .. }
                    | FeatureKind::Revolve { .. }
                    | FeatureKind::Sweep { .. }
                    | FeatureKind::Loft { .. }
                    | FeatureKind::Hole { .. }
                    | FeatureKind::Text { .. }
            )
        })
    }

    pub fn body(&self, field: &str, body: BodyId) -> Check {
        self.expect(field, body.feature, "must be a body, named by the feature that created it", |kind| {
            creates_bodies(self.features, kind)
        })
    }

    pub fn operation(&self, operation: &BodyOperation) -> Check {
        operation.target().map_or(Ok(()), |target| self.body("operation.target", target))
    }

    pub fn shape(&self, field: &str, shape: &ShapeRef, kind: ShapeKind) -> Check {
        shape_ref(field, shape, &[kind])?;
        shape.features().into_iter().try_for_each(|creator| self.earlier(field, creator).map(drop))
    }

    pub fn plane(&self, field: &str, plane: &PlaneRef) -> Check {
        let face = |name: &str, face| self.shape(&format!("{field}.{name}"), face, ShapeKind::Face);
        let offset = match plane {
            PlaneRef::Xy { offset } | PlaneRef::Xz { offset } | PlaneRef::Yz { offset } => offset,
            PlaneRef::Face { face: on, offset } => {
                face("face", on)?;
                offset
            }
            PlaneRef::Middle { first, second, offset } => {
                face("first", first)?;
                face("second", second)?;
                ensure(first != second, &format!("{field}.second"), "must be another face than the first")?;
                offset
            }
            PlaneRef::Turned { from, around, angle, offset } => {
                if let BasePlane::Face { face: on } = from {
                    face("from.face", on)?;
                }
                self.axis(&format!("{field}.around"), around)?;
                ensure(angle.abs() <= 360.0, &format!("{field}.angle"), "must be between -360 and 360 degrees")?;
                offset
            }
        };
        coordinate(&format!("{field}.offset"), *offset)
    }

    pub fn axis(&self, field: &str, axis: &AxisRef) -> Check {
        match axis {
            AxisRef::X | AxisRef::Y | AxisRef::Z => Ok(()),
            AxisRef::Edge { edge } => self.shape(&format!("{field}.edge"), edge, ShapeKind::Edge),
            AxisRef::SketchLine { sketch: id, line } => {
                self.sketch(&format!("{field}.sketch"), *id)?;
                let Some(Feature { kind: FeatureKind::Sketch { sketch }, .. }) = self.earlier(field, *id)? else {
                    return Ok(());
                };
                let line = lookup::find(&sketch.entities, *line)?;
                let is_line = matches!(line.geometry, SketchGeometry::Line { .. });
                ensure(is_line, &format!("{field}.line"), "must be a line")
            }
        }
    }

    fn expect(&self, field: &str, id: FeatureId, need: &str, fits: impl Fn(&FeatureKind) -> bool) -> Check {
        match self.earlier(field, id)? {
            Some(feature) => ensure(fits(&feature.kind), field, need),
            None => Ok(()),
        }
    }
}
