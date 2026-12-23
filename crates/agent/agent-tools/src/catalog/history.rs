use allsmith_session::Actor;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    AgentTools, ToolOutput, changes,
    tool::{Outcome, Tool},
};

const UNDO: &str = "\
Takes back the latest change, whoever made it: you, the user or another agent. project_info shows what it would be as \
`next_undo`. A script counts as one change. redo brings it back.";

const REDO: &str = "Repeats the change that undo took back. Any new change after an undo clears what could be redone.";

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Step {
    /// The `revision` of the last result you read.
    base_revision: u64,
}

pub fn tools() -> Vec<Tool> {
    vec![Tool::app("undo", UNDO, undo), Tool::app("redo", REDO, redo)]
}

fn undo(tools: &AgentTools, step: Step) -> Outcome<ToolOutput> {
    let outcome = tools.session().undo(Actor::Agent, Some(step.base_revision))?;
    Ok(ToolOutput::Json { value: changes::describe(&tools.session().snapshot(), &outcome, Vec::new())? })
}

fn redo(tools: &AgentTools, step: Step) -> Outcome<ToolOutput> {
    let outcome = tools.session().redo(Actor::Agent, Some(step.base_revision))?;
    Ok(ToolOutput::Json { value: changes::describe(&tools.session().snapshot(), &outcome, Vec::new())? })
}
