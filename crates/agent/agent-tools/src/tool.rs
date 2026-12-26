//! What a tool is made of.

use allsmith_session::ProjectView;
use schemars::JsonSchema;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;

use crate::{
    AgentTools, CancelFlag, ProjectDesk, ToolDefinition, ToolError, ToolOutput, arguments, schema, workspace::Workspace,
};

pub type Outcome<T = Value> = Result<T, ToolError>;

type DesignFn = Box<dyn Fn(&mut dyn Workspace, Value) -> Outcome + Send + Sync>;
type ProjectsFn = Box<dyn Fn(&dyn ProjectDesk, Value) -> Outcome + Send + Sync>;
type AppFn = Box<dyn Fn(&AgentTools, &CancelFlag, Value) -> Outcome<ToolOutput> + Send + Sync>;

pub struct Tool {
    pub name: &'static str,
    pub description: &'static str,
    pub schema: Value,
    pub read_only: bool,
    pub additive: bool,
    pub action: Action,
}

pub enum Action {
    /// Reads or changes documents. Scripts get these too, inside their transaction.
    Design(DesignFn),
    /// Needs the open project itself, so scripts cannot use it.
    App(AppFn),
    /// Changes which project is open. Only `ProjectTools` runs these.
    Projects(ProjectsFn),
}

/// The typed arguments of one tool. `Serialize` lets the parser spot fields it did not use.
pub trait Arguments: DeserializeOwned + Serialize + JsonSchema {}
impl<T: DeserializeOwned + Serialize + JsonSchema> Arguments for T {}

impl Tool {
    pub fn design<A: Arguments + 'static>(
        name: &'static str,
        description: &'static str,
        run: fn(&mut dyn Workspace, A) -> Outcome,
    ) -> Self {
        Self::prepared(name, description, |_| Ok(()), move |workspace, arguments, ()| run(workspace, arguments))
    }

    /// For a tool that changes nothing. It gets nothing to change the project with.
    pub fn reading<A: Arguments + 'static>(
        name: &'static str,
        description: &'static str,
        run: fn(&ProjectView<'_>, A) -> Outcome,
    ) -> Self {
        let run = move |workspace: &mut dyn Workspace, arguments, ()| run(&workspace.view(), arguments);
        Self::prepared(name, description, |_| Ok(()), run).read_only()
    }

    /// `prepare` rewrites the raw arguments before they are parsed. What it returns reaches `run`.
    pub fn prepared<A: Arguments + 'static, P: 'static>(
        name: &'static str,
        description: &'static str,
        prepare: fn(&mut Value) -> Outcome<P>,
        run: impl Fn(&mut dyn Workspace, A, P) -> Outcome + Send + Sync + 'static,
    ) -> Self {
        let action = move |workspace: &mut dyn Workspace, mut arguments: Value| {
            let prepared = prepare(&mut arguments)?;
            run(workspace, arguments::parse(arguments)?, prepared)
        };
        Self::new::<A>(name, description, Action::Design(Box::new(action)))
    }

    pub fn app<A: Arguments + 'static>(
        name: &'static str,
        description: &'static str,
        run: fn(&AgentTools, A) -> Outcome<ToolOutput>,
    ) -> Self {
        Self::cancellable(name, description, move |tools, _, arguments| run(tools, arguments))
    }

    /// Like `app`, for work that can be stopped half way.
    pub fn cancellable<A: Arguments + 'static>(
        name: &'static str,
        description: &'static str,
        run: impl Fn(&AgentTools, &CancelFlag, A) -> Outcome<ToolOutput> + Send + Sync + 'static,
    ) -> Self {
        let action =
            move |tools: &AgentTools, cancel: &CancelFlag, arguments| run(tools, cancel, arguments::parse(arguments)?);
        Self::new::<A>(name, description, Action::App(Box::new(action)))
    }

    pub fn projects<A: Arguments + 'static>(
        name: &'static str,
        description: &'static str,
        run: fn(&dyn ProjectDesk, A) -> Outcome,
    ) -> Self {
        let action = move |desk: &dyn ProjectDesk, arguments| run(desk, arguments::parse(arguments)?);
        Self::new::<A>(name, description, Action::Projects(Box::new(action)))
    }

    fn new<A: Arguments>(name: &'static str, description: &'static str, action: Action) -> Self {
        Self { name, description, schema: schema::of::<A>(), read_only: false, additive: false, action }
    }

    pub fn read_only(mut self) -> Self {
        self.read_only = true;
        self
    }

    pub fn additive(mut self) -> Self {
        self.additive = true;
        self
    }

    pub fn with_schema(mut self, change: impl FnOnce(&mut Value)) -> Self {
        change(&mut self.schema);
        self
    }

    pub fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: self.name.to_owned(),
            description: self.description.to_owned(),
            input_schema: self.schema.clone(),
            read_only: self.read_only,
            additive: self.additive,
        }
    }
}
