use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    guide::GUIDE,
    tool::{Outcome, Tool},
    workspace::Workspace,
};

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ProjectInfo {}

pub fn tools() -> Vec<Tool> {
    vec![Tool::design("project_info", GUIDE, project_info).read_only()]
}

fn project_info(workspace: &mut dyn Workspace, _: ProjectInfo) -> Outcome {
    let snapshot = workspace.snapshot();
    let project = &snapshot.project;
    Ok(json!({
        "name": project.name,
        "revision": snapshot.revision,
        "display_units": project.units,
        "unsaved_changes": snapshot.dirty,
        "parts": project.parts.len(),
        "assemblies": project.assemblies.len(),
        "drawings": project.drawings.len(),
        "circuits": project.circuits.len(),
        "boards": project.boards.len(),
        "next_undo": snapshot.undo,
        "next_redo": snapshot.redo,
    }))
}
