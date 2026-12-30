//! What makes one sketch into another, as edits that Session carries out.

use allsmith_doc_model::{Sketch, SketchEdit, SketchEntity, SketchGeometry};

/// In an order in which each edit finds what it needs: points come before the curves through them, and rules go before
/// what they are about.
pub fn between(before: &Sketch, after: &Sketch) -> Vec<SketchEdit> {
    let is_point = |entity: &&SketchEntity| matches!(entity.geometry, SketchGeometry::Point { .. });
    let known = |entity: &SketchEntity| before.entities.iter().find(|known| known.id == entity.id);
    let is_gone = |entity: &&SketchEntity| after.entities.iter().all(|left| left.id != entity.id);

    let old_rules = before.constraints.iter().filter(|constraint| !after.constraints.contains(constraint));
    let new_rules = after.constraints.iter().filter(|constraint| !before.constraints.contains(constraint));
    let (new_points, new_curves): (Vec<_>, Vec<_>) =
        after.entities.iter().filter(|entity| known(entity).is_none()).partition(is_point);
    let changed = after.entities.iter().filter_map(|entity| known(entity).map(|known| (known, entity)));
    let reshaped = changed.clone().filter(|(old, new)| old.geometry != new.geometry);
    let turned = changed.filter(|(old, new)| old.construction != new.construction);
    let (old_points, old_curves): (Vec<_>, Vec<_>) = before.entities.iter().filter(is_gone).partition(is_point);

    let mut edits = Vec::new();
    edits.extend(old_rules.map(|constraint| SketchEdit::RemoveConstraint { constraint: constraint.id }));
    let added = new_points.into_iter().chain(new_curves);
    edits.extend(added.map(|entity| SketchEdit::AddEntity { entity: entity.clone() }));
    edits.extend(reshaped.map(|(_, new)| SketchEdit::Reshape { entity: new.id, geometry: new.geometry.clone() }));
    edits.extend(turned.map(|(_, new)| SketchEdit::SetConstruction { entity: new.id, construction: new.construction }));
    let removed = old_curves.into_iter().chain(old_points);
    edits.extend(removed.map(|entity| SketchEdit::RemoveEntity { entity: entity.id }));
    edits.extend(new_rules.map(|constraint| SketchEdit::AddConstraint { constraint: constraint.clone() }));
    edits
}
