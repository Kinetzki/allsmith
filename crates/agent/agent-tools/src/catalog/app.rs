//! The program around the project.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{routing, window};
use crate::{
    AgentTools, ToolError, ToolOutput,
    tool::{Outcome, Tool},
};

const APP_INFO: &str = "\
Shows what goes on around the project. `runs_in` is `app` while the user has it open in allsmith, or `server` when you \
work on its folder alone and every change is saved at once. `folder` is where the project lies. \
`protected_from_crash` is false when some of the unsaved work would be lost. `recovery` is `available` when an earlier \
run left unsaved work behind that nobody has restored yet, and `damaged` when that cannot be read. `router` is the \
latest job of the automatic router, whoever started it.

`window` is what the user sees in the app. `panes` are the documents side by side, the active one first, with \
the `view` in which each board is shown. `selected` is what the user has picked in the active one, so use it when they \
say \"this\" or \"here\". `items` have the names that edits take, and the `reference` of a component. `shapes` are faces \
and edges as get_topology names them. `busy_with` says what the user is in the middle of.";

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct AppInfo {}

pub fn tools() -> Vec<Tool> {
    vec![Tool::app("app_info", APP_INFO, app_info).read_only()]
}

fn app_info(tools: &AgentTools, _: AppInfo) -> Outcome<ToolOutput> {
    let (host, session) = (tools.host()?, tools.session());
    let project = session.view();
    let snapshot = project.snapshot();
    let window = match host.window().map(|window| window.state()) {
        None => Value::Null,
        Some(Ok(state)) => window::describe(&project, &state)?,
        Some(Err(silent)) => json!({ "error": ToolError::from(silent).code }),
    };
    let value = json!({
        "runs_in": host.program(),
        "version": env!("CARGO_PKG_VERSION"),
        "folder": host.folder().to_string_lossy(),
        "revision": snapshot.revision,
        "unsaved_changes": snapshot.dirty,
        "protected_from_crash": !snapshot.unprotected,
        "recovery": session.recovery(),
        "window": window,
        "router": tools.jobs().report().as_ref().map(routing::describe).transpose()?,
    });
    Ok(ToolOutput::Json { value })
}
