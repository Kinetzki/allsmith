//! What a script can reach: the design tools, working on the script's own transaction.

use allsmith_script_sandbox::{HostError, ToolHost};
use allsmith_session::Transaction;
use serde_json::{Value, json};

use crate::{
    ToolError, arguments, errors,
    tool::{Action, Tool},
};

pub struct ScriptHost<'a, 's> {
    tools: &'a [Tool],
    transaction: &'a mut Transaction<'s>,
    /// Kept here as well, because a script that fails returns none.
    pub logs: Vec<String>,
    /// The last error of a tool. The exception that the script gets has no room for its details.
    pub refusal: Option<ToolError>,
}

impl<'a, 's> ScriptHost<'a, 's> {
    pub fn new(tools: &'a [Tool], transaction: &'a mut Transaction<'s>) -> Self {
        Self { tools, transaction, logs: Vec::new(), refusal: None }
    }

    fn run(&mut self, name: &str, mut arguments: Value) -> Result<Value, ToolError> {
        let tool = self.tools.iter().find(|tool| tool.name == name);
        let Some(Tool { action: Action::Design(run), read_only, .. }) = tool else {
            let message = format!("scripts cannot use {name}; call it by itself, before or after the script");
            return Err(errors::error("NOT_IN_SCRIPTS", message));
        };
        if !read_only {
            fill_base_revision(&mut arguments, self.transaction.view().revision())?;
        }
        arguments::check_size(&arguments)?;
        run(self.transaction, arguments)
    }
}

/// Nobody else can change the project while the script runs, so it need not follow revisions.
/// One that does is still told when it follows the wrong one.
fn fill_base_revision(arguments: &mut Value, current: u64) -> Result<(), ToolError> {
    let Value::Object(fields) = arguments else { return Ok(()) };
    let given = fields.entry("base_revision").or_insert_with(|| json!(current));
    if given.as_u64().is_some_and(|given| given != current) {
        return Err(errors::error(
            "STALE_REVISION",
            format!("inside this script the revision is {current}, or leave base_revision out"),
        ));
    }
    Ok(())
}

impl ToolHost for ScriptHost<'_, '_> {
    fn tools(&self) -> Vec<String> {
        let for_scripts = self.tools.iter().filter(|tool| matches!(tool.action, Action::Design(_)));
        for_scripts.map(|tool| tool.name.to_owned()).collect()
    }

    fn tools_elsewhere(&self) -> Vec<String> {
        let others = self.tools.iter().filter(|tool| !matches!(tool.action, Action::Design(_)));
        others.map(|tool| tool.name.to_owned()).collect()
    }

    fn call(&mut self, tool: &str, arguments: Value) -> Result<Value, HostError> {
        self.run(tool, arguments).map_err(|refusal| {
            let ToolError { code, message, .. } = refusal.clone();
            self.refusal = Some(refusal);
            HostError { code, message }
        })
    }

    fn log(&mut self, line: &str) {
        self.logs.push(line.to_owned());
    }

    fn is_cancelled(&self) -> bool {
        self.transaction.is_cancelled()
    }
}
