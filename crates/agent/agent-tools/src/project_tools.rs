//! The tools that lead from one project to another.

use std::sync::Arc;

use serde_json::Value;

use crate::{
    CancelFlag, ProjectDesk, ToolDispatcher, ToolError, ToolOutput, catalog::projects, errors, tool::Action,
    tool::Tool, tools::answer,
};

/// Apart from the tools of the open project, because these close it, and work without one as well.
pub struct ProjectTools {
    desk: Arc<dyn ProjectDesk>,
    tools: Vec<Tool>,
}

impl ProjectTools {
    pub fn new(desk: Arc<dyn ProjectDesk>) -> Self {
        Self { desk, tools: projects::tools() }
    }

    pub fn has(&self, tool: &str) -> bool {
        self.tools.iter().any(|known| known.name == tool)
    }
}

impl ToolDispatcher for ProjectTools {
    fn dispatch_cancellable(&self, tool: &str, arguments: Value, _: &CancelFlag) -> Result<ToolOutput, ToolError> {
        let tool = self.tools.iter().find(|known| known.name == tool);
        let Some(Tool { name, action: Action::Projects(run), .. }) = tool else { return Err(errors::unknown_tool()) };
        answer(name, arguments, |arguments| run(&*self.desk, arguments).map(|value| ToolOutput::Json { value }))
    }
}
