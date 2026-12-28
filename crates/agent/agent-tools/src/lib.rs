//! The typed tool catalog that agents call.

mod arguments;
mod catalog;
mod changes;
mod checks;
mod dispatcher;
mod errors;
mod guide;
mod host;
mod labels;
mod pages;
mod paths;
mod project_tools;
mod projects;
mod registry;
mod renderer;
mod schema;
mod script_host;
mod shapes;
mod tool;
mod tools;
mod waiting;
mod window;
mod workspace;

pub use allsmith_script_sandbox::CancelFlag;
pub use dispatcher::{ToolDefinition, ToolDispatcher, ToolError, ToolOutput};
pub use guide::GUIDE;
pub use host::{Host, Program, Run};
pub use project_tools::ProjectTools;
pub use projects::{KnownProject, KnownProjects, Opened, ProjectDesk};
pub use renderer::{LazyRenderer, ModelRenderer};
pub use tools::{AgentTools, tool_definitions};
pub use window::{
    BoardLook, Selected, SelectedComponent, SelectedShape, ShownPane, ShownPlace, ToShow, Window, WindowError,
    WindowState,
};
