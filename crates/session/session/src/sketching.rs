//! Sketch tools (D146): a wish such as a rounded corner becomes one change with all its edits.

use std::collections::{BTreeMap, BTreeSet};

use allsmith_doc_model::{
    Command, ConstraintId, DocError, EntityId, Feature, FeatureId, FeatureKind, PartId, Sketch, SketchConstraint,
    SketchEdit, SketchEntity, edited_sketch,
};
use allsmith_sketch_tools::{SketchTool, draw};
use serde::Serialize;
use ts_rs::TS;

use crate::{
    ChangeOutcome, ProjectView, Session, SessionError, SketchToolRequest,
    labels::sketch_tool,
    model::{Model, not_found},
    session::logged,
};

/// What a sketch tool did.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct Sketched {
    pub outcome: ChangeOutcome,
    /// New points and curves, where the solver has put them.
    pub made: Vec<SketchEntity>,
    /// New rules, among them the sizes.
    pub rules: Vec<SketchConstraint>,
    /// Rules that had to go, because what they were about is gone.
    pub dropped: Vec<SketchConstraint>,
}

/// What a sketch tool would do.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct SketchPreview {
    /// What would be new or have another form, with the points that it goes through.
    pub entities: Vec<SketchEntity>,
    /// What would go or get another form.
    pub replaced: Vec<EntityId>,
    /// Rules that would go.
    pub dropped: Vec<ConstraintId>,
}

impl Session {
    pub fn use_sketch_tool(&self, request: SketchToolRequest) -> Result<Sketched, SessionError> {
        let SketchToolRequest { actor, base_revision, part, sketch, points, tool } = request;
        logged(actor, "use_sketch_tool", || {
            let mut writer = self.begin(actor, base_revision)?;
            let before = find(&writer.model, part, sketch)?.clone();
            let command = command(&writer.model, part, sketch, &points, &tool)?;
            let outcome = self.change(&mut writer, actor, &[command], Some(sketch_tool(&tool).to_owned()))?;
            Ok(sketched(outcome, &before, find(&writer.model, part, sketch)?))
        })
    }
}

impl ProjectView<'_> {
    pub fn preview_sketch_tool(
        &self,
        part: PartId,
        sketch: FeatureId,
        tool: &SketchTool,
    ) -> Result<SketchPreview, SessionError> {
        let before = find(self.model(), part, sketch)?;
        let drawn = draw(before, tool)?;
        let made = only_in(&drawn.sketch, before);
        let with_points = made.iter().flat_map(|entity| entity.geometry.points().into_iter().chain([entity.id]));
        let shown: BTreeSet<_> = with_points.collect();
        let entities = drawn.sketch.entities.iter().filter(|entity| shown.contains(&entity.id)).cloned().collect();
        let replaced = only_in(before, &drawn.sketch).into_iter().map(|entity| entity.id).collect();
        Ok(SketchPreview { entities, replaced, dropped: drawn.dropped })
    }
}

/// What `points` and the tool after them have to change.
pub(crate) fn command(
    model: &Model,
    part: PartId,
    sketch: FeatureId,
    points: &[SketchEdit],
    tool: &SketchTool,
) -> Result<Command, SessionError> {
    let before = find(model, part, sketch)?;
    let drawn = if points.is_empty() {
        draw(before, tool)?
    } else {
        draw(sketch_of(&edited_sketch(&model.project, part, sketch, points)?)?, tool)?
    };
    Ok(Command::EditSketch { part, sketch, edits: drawn.edits(before) })
}

pub(crate) fn find(model: &Model, part: PartId, sketch: FeatureId) -> Result<&Sketch, SessionError> {
    let part = model.project.part(part).ok_or_else(|| not_found("part", part))?;
    let step = part.features.iter().find(|feature| feature.id == sketch);
    sketch_of(step.ok_or_else(|| not_found("feature", sketch))?)
}

fn sketch_of(step: &Feature) -> Result<&Sketch, SessionError> {
    match &step.kind {
        FeatureKind::Sketch { sketch } => Ok(sketch),
        _ => {
            let reason = "must name a sketch feature".to_owned();
            Err(DocError::InvalidArgs { field: "sketch".to_owned(), reason }.into())
        }
    }
}

pub(crate) fn sketched(outcome: ChangeOutcome, before: &Sketch, after: &Sketch) -> Sketched {
    let known: BTreeSet<_> = before.entities.iter().map(|entity| entity.id).collect();
    let made = after.entities.iter().filter(|entity| !known.contains(&entity.id)).cloned().collect();
    let (rules, dropped) = (new_rules(before, after), new_rules(after, before));
    Sketched { outcome, made, rules, dropped }
}

fn new_rules(before: &Sketch, after: &Sketch) -> Vec<SketchConstraint> {
    let known: BTreeSet<_> = before.constraints.iter().map(|constraint| constraint.id).collect();
    after.constraints.iter().filter(|constraint| !known.contains(&constraint.id)).cloned().collect()
}

/// What `other` lacks or has in another form.
fn only_in<'a>(sketch: &'a Sketch, other: &Sketch) -> Vec<&'a SketchEntity> {
    let others: BTreeMap<_, _> = other.entities.iter().map(|entity| (entity.id, &entity.geometry)).collect();
    sketch.entities.iter().filter(|entity| others.get(&entity.id) != Some(&&entity.geometry)).collect()
}
