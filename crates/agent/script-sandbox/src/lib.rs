//! Runs agent JavaScript with only the design commands available.
//!
//! The source is the body of an async function: it hands back a value with a top-level `return`,
//! and top-level `await` works. The script sees the standard JavaScript objects, `console.log`
//! and a global `design` object with one function per tool of the [`ToolHost`].

mod abandoned;
mod api;
mod bindings;
mod console;
mod engine;
mod failure;
mod json;
mod rejections;
mod runner;
mod stop;

pub use api::{CancelFlag, HostError, Limits, ScriptError, ScriptOutput, ToolHost};
pub use runner::run;
