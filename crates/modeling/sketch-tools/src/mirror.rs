//! Copies across a line that follow their originals.

use std::collections::{BTreeMap, BTreeSet};

use allsmith_doc_model::{ConstraintRule, EntityId, SketchGeometry};
use allsmith_sketch_outline::{SAME_POINT, SegmentKind};

use crate::{
    ToolError,
    draft::Draft,
    error::invalid,
    plane::{distance, moved, way},
    track::Track,
};

pub fn mirror(draft: &mut Draft, entities: &[EntityId], line: EntityId) -> Result<(), ToolError> {
    let across = draft.segment(line).filter(|segment| segment.kind == SegmentKind::Line);
    let across = Track::of(&across.ok_or_else(|| invalid("line", "has to be a line of the sketch"))?);
    let chosen: BTreeSet<EntityId> = entities.iter().copied().collect();
    if chosen.contains(&line) {
        return Err(invalid("entities", "must not contain the line itself"));
    }
    let originals = draft.sketch.entities.iter().filter(|entity| chosen.contains(&entity.id));
    let originals: Vec<_> = originals.cloned().collect();
    if originals.is_empty() || originals.len() < chosen.len() {
        return Err(invalid("entities", "have to be points, lines, arcs and circles of the sketch"));
    }

    let mut twins: BTreeMap<EntityId, EntityId> = BTreeMap::new();
    let known = draft.sketch.entities.len();
    for original in &originals {
        let points = original.geometry.points();
        let points = if points.is_empty() { vec![original.id] } else { points };
        for point in &points {
            if !twins.contains_key(point) {
                twins.insert(*point, twin(draft, *point, line, &across));
            }
        }
        // It lies on the line, or around a point of it.
        if points.iter().all(|point| twins[point] == *point) {
            continue;
        }
        let copy = match original.geometry {
            SketchGeometry::Point { .. } => twins[&original.id],
            SketchGeometry::Line { start, end } => draft.line(twins[&start], twins[&end]),
            // Seen from behind, it runs the other way.
            SketchGeometry::Arc { center, start, end } => draft.arc(twins[&center], twins[&end], twins[&start]),
            SketchGeometry::Circle { center, radius } => {
                let copy = draft.add(SketchGeometry::Circle { center: twins[&center], radius });
                draft.rule(ConstraintRule::Equal { a: original.id, b: copy });
                copy
            }
        };
        if original.construction {
            draft.set_construction(copy);
        }
    }
    if draft.sketch.entities.len() == known {
        return Err(invalid("entities", "lie on the line, so there is nothing to mirror"));
    }
    Ok(())
}

/// The point on the other side. One on the line belongs to both sides, and has to stay there for that.
fn twin(draft: &mut Draft, point: EntityId, line: EntityId, across: &Track) -> EntityId {
    let Some(at) = draft.at(point) else { return point };
    let foot = across.nearest(at);
    if distance(at, foot) < SAME_POINT {
        draft.hold_on(point, line);
        return point;
    }
    let twin = draft.point(moved(at, way(at, foot), 2.0));
    draft.rule(ConstraintRule::Symmetric { a: point, b: twin, line });
    twin
}
