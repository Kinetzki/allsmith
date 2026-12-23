//! Sketch edits. Each one is checked against the result of those before it.

use std::collections::BTreeSet;

use crate::{
    ConstraintRule, DocError, EntityId, FeatureId, FeatureKind, Part, Sketch, SketchEdit, SketchGeometry,
    lookup::{find, find_mut, position, remove},
    validate::{
        Links, Scope, sketch as check,
        values::{self, Within, invalid},
    },
};

/// The sketch as it will be after `edits`. The part is not changed.
pub(crate) fn edited_sketch(part: &Part, id: FeatureId, edits: &[SketchEdit]) -> Result<Sketch, DocError> {
    let at = position(&part.features, id)?;
    let FeatureKind::Sketch { sketch } = &part.features[at].kind else {
        return Err(invalid("sketch", "must name a sketch feature"));
    };
    let scope = Scope { features: &part.features, at, links: Links::Live };
    values::ensure(!edits.is_empty(), "edits", "must not be empty")?;
    let mut sketch = sketch.clone();
    for (index, edit) in edits.iter().enumerate() {
        apply_edit(scope, &mut sketch, edit).within_item("edits", index)?;
    }
    Ok(sketch)
}

fn apply_edit(scope: Scope<'_>, sketch: &mut Sketch, edit: &SketchEdit) -> Result<(), DocError> {
    match edit {
        SketchEdit::SetPlane { plane } => {
            scope.plane("plane", plane)?;
            sketch.plane = plane.clone();
        }
        SketchEdit::AddEntity { entity } => {
            values::unused_id("entity.id", &sketch.entities, entity.id)?;
            check::entity(sketch, entity).within("entity")?;
            sketch.entities.push(entity.clone());
            check::size(sketch)?;
        }
        SketchEdit::RemoveEntity { entity } => remove_entity(sketch, *entity)?,
        SketchEdit::MovePoint { point, to } => {
            values::point("to", to)?;
            let SketchGeometry::Point { at } = &mut find_mut(&mut sketch.entities, *point)?.geometry else {
                return Err(invalid("point", "must be a point"));
            };
            *at = *to;
        }
        SketchEdit::SetCircleRadius { circle, radius: new } => {
            values::length("radius", *new)?;
            let SketchGeometry::Circle { radius, .. } = &mut find_mut(&mut sketch.entities, *circle)?.geometry else {
                return Err(invalid("circle", "must be a circle"));
            };
            *radius = *new;
        }
        SketchEdit::SetConstruction { entity, construction } => {
            find_mut(&mut sketch.entities, *entity)?.construction = *construction;
        }
        SketchEdit::AddConstraint { constraint } => {
            values::unused_id("constraint.id", &sketch.constraints, constraint.id)?;
            check::constraint(sketch, constraint).within("constraint")?;
            sketch.constraints.push(constraint.clone());
            check::size(sketch)?;
        }
        SketchEdit::RemoveConstraint { constraint } => {
            remove(&mut sketch.constraints, *constraint)?;
        }
        SketchEdit::SetConstraintValue { constraint, value } => {
            let mut changed = find(&sketch.constraints, *constraint)?.clone();
            match &mut changed.rule {
                ConstraintRule::Distance { value: number, .. }
                | ConstraintRule::HorizontalDistance { value: number, .. }
                | ConstraintRule::VerticalDistance { value: number, .. }
                | ConstraintRule::Radius { value: number, .. }
                | ConstraintRule::Angle { degrees: number, .. } => *number = *value,
                _ => return Err(invalid("constraint", "has no number to change")),
            }
            check::constraint(sketch, &changed).map_err(|error| match error {
                DocError::InvalidArgs { reason, .. } => invalid("value", reason),
                other => other,
            })?;
            *find_mut(&mut sketch.constraints, *constraint)? = changed;
        }
    }
    Ok(())
}

fn remove_entity(sketch: &mut Sketch, id: EntityId) -> Result<(), DocError> {
    find(&sketch.entities, id)?;
    let mut doomed = BTreeSet::from([id]);
    let curves = sketch.entities.iter().filter(|entity| entity.geometry.points().contains(&id));
    doomed.extend(curves.map(|curve| curve.id));
    sketch.entities.retain(|entity| !doomed.contains(&entity.id));
    sketch.constraints.retain(|constraint| constraint.rule.entities().iter().all(|used| !doomed.contains(used)));
    Ok(())
}
