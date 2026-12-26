//! What becomes of unsaved work.

use allsmith_session::{ErrorCode, SessionError};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    AgentTools, Program, ToolError, ToolOutput, changes, errors,
    tool::{Outcome, Tool},
};

const SAVE_PROJECT: &str = "\
Writes everything that is unsaved into the project's folder, also changes of the user. Call it when the user wants it, or \
when a piece of work is done and checked. If anyone has changed something since you have read the project, you get \
STALE_REVISION: read what is new before you save it. undo still works afterwards.

project_info says in `unsaved_changes` whether there is anything to save. A router that still works goes on, and what it \
finds is unsaved again. Where no app is running, every change is saved at once and nothing is left to do here.";

const RESTORE_PROJECT: &str = "\
Brings back the work that an earlier run of allsmith has left unsaved, for example after a crash. app_info says in \
`recovery` whether there is any. Until that is settled every other change is refused (RECOVERY_PENDING). It comes back as \
one step, which undo takes back, and stays unsaved until save_project.

It is refused when the project's files have changed since, or when the record is damaged. What to give up then is for the \
user to decide in the app, and so is discarding the work.";

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct AtRevision {
    /// The `revision` of the last result you read.
    base_revision: u64,
}

pub fn tools() -> Vec<Tool> {
    vec![
        Tool::app("save_project", SAVE_PROJECT, save_project),
        Tool::app("restore_project", RESTORE_PROJECT, restore_project).additive(),
    ]
}

fn save_project(tools: &AgentTools, AtRevision { base_revision }: AtRevision) -> Outcome<ToolOutput> {
    let session = tools.session();
    let mut value = json!({ "saved": true, "revision": base_revision });
    if tools.host()?.program() == Program::Server {
        value["revision"] = json!(session.snapshot().revision);
        value["remark"] = json!("Every change is saved at once here, so nothing was left to do.");
    } else {
        session.save_for_agent(Some(base_revision)).map_err(left_to_the_user)?;
    }
    Ok(ToolOutput::Json { value })
}

fn restore_project(tools: &AgentTools, AtRevision { base_revision }: AtRevision) -> Outcome<ToolOutput> {
    if tools.host()?.program() == Program::Server {
        return Err(errors::error(
            "NOT_IN_APP",
            "Every change is saved at once here, so there is no unsaved work that could be restored.",
        ));
    }
    let session = tools.session();
    let outcome = session.restore_for_agent(Some(base_revision)).map_err(left_to_the_user)?;
    Ok(ToolOutput::Json { value: changes::describe(&session.snapshot(), &outcome, Vec::new())? })
}

/// Two versions of the project stand against each other, and the usual advice is to repeat a change.
fn left_to_the_user(refused: SessionError) -> ToolError {
    match refused.code {
        ErrorCode::ExternalChangeConflict => {
            let message = "Nothing was changed. Another program has changed the project's files, which the details \
                           list. Only the user can decide which version stays, in the app.";
            ToolError { details: refused.details, ..errors::error("EXTERNAL_CHANGE_CONFLICT", message) }
        }
        _ => refused.into(),
    }
}
