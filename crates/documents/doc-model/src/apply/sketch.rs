//! Sketch edits. Each one is checked against the result of those before it.

use std::{collections::BTreeSet, mem::discriminant};

use crate::{
    DocError, EntityId, Feature, FeatureId, FeatureKind, PartId, Project, Sketch, SketchConstraint, SketchEdit,
    SketchGeometry,
    formulas::{self, Results},
    lookup::{find, find_mut, position, remove},
    validate::{
        Links, Scope, sketch as check,
        values::{self, Within, invalid},
    },
};

/// The sketch step as it will be after `edits`. The project is not changed.
pub fn edited_sketch(
    project: &Project,
    part: PartId,
    id: FeatureId,
    edits: &[SketchEdit],
) -> Result<Feature, DocError> {
    let part = find(&project.parts, part)?;
    let at = position(&part.features, id)?;
    let mut step = part.features[at].clone();
    sketch_in(&mut step)?;
    let scope = Scope { features: &part.features, at, links: Links::Live };
    let results = Results::of(&project.numbers);
    values::ensure(!edits.is_empty(), "edits", "must not be empty")?;
    for (index, edit) in edits.iter().enumerate() {
        apply_edit(scope, &results, &mut step, edit).within_item("edits", index)?;
    }
    Ok(step)
}

fn sketch_in(step: &mut Feature) -> Result<&mut Sketch, DocError> {
    match &mut step.kind {
        FeatureKind::Sketch { sketch } => Ok(sketch),
        _ => Err(invalid("sketch", "must name a sketch feature")),
    }
}

fn apply_edit(scope: Scope<'_>, results: &Results<'_>, step: &mut Feature, edit: &SketchEdit) -> Result<(), DocError> {
    let sketch = sketch_in(step)?;
    match edit {
        SketchEdit::SetPlane { plane, formulas } => {
            let moved = FeatureKind::Sketch { sketch: Sketch { plane: plane.clone(), ..sketch.clone() } };
            *step = formulas::edited(step, &moved, formulas.as_ref(), results)?;
            scope.plane("plane", &sketch_in(step)?.plane)?;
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
        SketchEdit::Reshape { entity, geometry } => {
            let mut changed = find(&sketch.entities, *entity)?.clone();
            let is_point = matches!(changed.geometry, SketchGeometry::Point { .. });
            values::ensure(!is_point, "entity", "must be a line, arc or circle")?;
            let is_same_type = discriminant(&changed.geometry) == discriminant(geometry);
            values::ensure(is_same_type, "geometry", "must have the same type as before")?;
            changed.geometry = geometry.clone();
            check::entity(sketch, &changed)?;
            *find_mut(&mut sketch.entities, *entity)? = changed;
        }
        SketchEdit::SetConstruction { entity, construction } => {
            find_mut(&mut sketch.entities, *entity)?.construction = *construction;
        }
        SketchEdit::AddConstraint { constraint } => {
            values::unused_id("constraint.id", &sketch.constraints, constraint.id)?;
            let mut constraint = constraint.clone();
            formulas::follow_rule(&mut constraint, results).within("constraint")?;
            check::constraint(sketch, &constraint).within("constraint")?;
            sketch.constraints.push(constraint);
            check::size(sketch)?;
        }
        SketchEdit::RemoveConstraint { constraint } => {
            remove(&mut sketch.constraints, *constraint)?;
        }
        SketchEdit::SetConstraintValue { constraint, value } => {
            let mut changed = find(&sketch.constraints, *constraint)?.clone();
            let number = changed.rule.number_mut().ok_or_else(|| invalid("constraint", "has no number to change"))?;
            *number = *value;
            changed.formula = None;
            put_constraint(sketch, changed, "value")?;
        }
        SketchEdit::SetConstraintFormula { constraint, formula } => {
            let mut changed = find(&sketch.constraints, *constraint)?.clone();
            changed.formula = Some(formula.trim().to_owned());
            formulas::follow_rule(&mut changed, results)?;
            put_constraint(sketch, changed, "formula")?;
        }
    }
    Ok(())
}

/// `field` is what the edit calls the number of the constraint.
fn put_constraint(sketch: &mut Sketch, changed: SketchConstraint, field: &str) -> Result<(), DocError> {
    check::constraint(sketch, &changed).map_err(|error| match error {
        DocError::InvalidArgs { reason, .. } => invalid(field, reason),
        other => other,
    })?;
    let id = changed.id;
    *find_mut(&mut sketch.constraints, id)? = changed;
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
