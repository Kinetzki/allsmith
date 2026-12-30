//! What an agent is told after a change, and about anything that is broken.

use allsmith_doc_model::{self as doc_model, BodyId, Command, DocError, FeatureId, Member, PartId, Project};
use allsmith_session::{AssemblyState, ChangeOutcome, SessionError, Snapshot};
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::{ToolError, errors, labels::Labels, pages, tool::Outcome, workspace::Workspace};

/// Applies the commands and describes the result. `more` adds fields the tool knows about, and
/// sees the project as it is afterwards.
pub fn apply(
    workspace: &mut dyn Workspace,
    base_revision: u64,
    commands: Vec<Command>,
    more: impl FnOnce(&Snapshot) -> Vec<(&'static str, Value)>,
) -> Outcome {
    let outcome = workspace.apply(base_revision, commands)?;
    let snapshot = workspace.view().snapshot();
    let more = more(&snapshot);
    describe(&snapshot, &outcome, more)
}

/// Applies commands that each stand for one of the agent's `edits`. A refusal says which one it was.
pub fn apply_edits(
    workspace: &mut dyn Workspace,
    base_revision: u64,
    commands: Vec<Command>,
    labels: &Labels,
) -> Outcome {
    let applied = apply(workspace, base_revision, commands.clone(), |_| vec![("ids", json!(labels))]);
    applied.map_err(|refused| {
        let snapshot = workspace.view().snapshot();
        let is_about_an_edit = matches!(refused.code.as_str(), "INVALID_ARGS" | "NOT_FOUND");
        if !is_about_an_edit || snapshot.revision != base_revision {
            return refused;
        }
        refused_edit(&snapshot.project, &commands).unwrap_or(refused)
    })
}

fn refused_edit(project: &Project, commands: &[Command]) -> Option<ToolError> {
    let mut project = project.clone();
    for (index, command) in commands.iter().enumerate() {
        match doc_model::apply(&project, command) {
            Ok(changed) => project = changed,
            Err(DocError::InvalidArgs { field, reason }) => {
                let field = format!("edits[{index}].{field}");
                return Some(SessionError::from(DocError::InvalidArgs { field, reason }).into());
            }
            Err(error) => {
                let ToolError { code, message, details } = SessionError::from(error).into();
                return Some(ToolError { code, message: format!("edits[{index}]: {message}"), details });
            }
        }
    }
    None
}

pub fn describe(snapshot: &Snapshot, outcome: &ChangeOutcome, more: Vec<(&'static str, Value)>) -> Outcome {
    let mut reply = Map::new();
    reply.insert("revision".to_owned(), json!(outcome.revision));
    reply.extend(more.into_iter().map(|(name, value)| (name.to_owned(), value)));
    reply.insert("changed".to_owned(), to_json(&outcome.changed)?);
    let mut problems = problems(snapshot)?;
    for problem in &mut problems {
        let details = outcome.failures.iter().find(|failure| problem["feature"] == json!(failure.feature));
        if let Some(failure) = details.filter(|failure| !failure.details.is_null()) {
            problem["details"] = failure.details.clone();
        }
    }
    reply.insert("problems".to_owned(), Value::Array(problems));
    if !outcome.warnings.is_empty() {
        reply.insert("warnings".to_owned(), to_json(&outcome.warnings)?);
    }
    if !outcome.left_out.is_empty() {
        reply.insert("left_out".to_owned(), pages::first_of(&outcome.left_out)?);
    }
    Ok(Value::Object(reply))
}

/// Every feature that is broken or skipped, and every joint and instance without a place. What is switched off is no
/// problem (D145).
pub fn problems(snapshot: &Snapshot) -> Outcome<Vec<Value>> {
    let mut problems = Vec::new();
    for part in &snapshot.project.parts {
        let Some(state) = snapshot.parts.get(&part.id) else { continue };
        for feature in &part.features {
            let status = state.features.get(&feature.id).map(to_json).transpose()?.unwrap_or_default();
            if status.is_null() || status["type"] == "ok" || status["type"] == "off" {
                continue;
            }
            problems.push(json!({
                "part": part.id,
                "part_name": part.name,
                "feature": feature.id,
                "feature_name": feature.name,
                "status": status,
            }));
        }
    }
    for assembly in &snapshot.project.assemblies {
        let Some(AssemblyState { broken_joints, missing_parts, .. }) = snapshot.assemblies.get(&assembly.id) else {
            continue;
        };
        let about = |field: &str, id: Value, reason: &str| json!({ "assembly": assembly.id, "assembly_name": assembly.name, field: id, "reason": reason });
        problems.extend(broken_joints.iter().map(|(joint, reason)| about("joint", json!(joint), reason)));
        let missing = assembly.instances.iter().filter(|instance| missing_parts.contains(&instance.id));
        problems.extend(missing.map(|instance| {
            let what = match instance.member {
                Member::Part(_) => "part",
                Member::Board(_) => "board",
            };
            about("instance", json!(instance.id), &format!("its {what} was deleted, so it cannot be shown"))
        }));
    }
    Ok(problems)
}

/// Bodies that `feature` created and that still exist.
pub fn bodies_of(snapshot: &Snapshot, part: PartId, feature: FeatureId) -> Vec<BodyId> {
    let state = snapshot.parts.get(&part);
    let bodies = state.into_iter().flat_map(|state| &state.bodies);
    bodies.filter(|body| body.feature == feature).copied().collect()
}

pub fn to_json(value: &impl Serialize) -> Outcome {
    serde_json::to_value(value).map_err(errors::internal)
}
