//! Turns what a script threw into a [`ScriptError`].

use rquickjs::{Coerced, Ctx, Exception, JobError, Value};

use crate::{ScriptError, json};

pub const FILE_NAME: &str = "script.js";

const MAX_MESSAGE_BYTES: usize = 2000;
const MAX_CODE_BYTES: usize = 64;
/// Room for more than the ten frames that the engine writes.
const MAX_STACK_BYTES: usize = 8 * 1024;
const OUT_OF_MEMORY: &str = "out of memory";

/// What the script threw, detached from the engine.
#[derive(Debug, Clone, PartialEq)]
pub struct Thrown {
    line: Option<u32>,
    code: Option<String>,
    message: String,
}

impl Thrown {
    pub fn message(message: &str) -> Self {
        Self { line: None, code: None, message: message.to_owned() }
    }

    pub fn from_engine(ctx: &Ctx<'_>, error: rquickjs::Error) -> Self {
        match error {
            rquickjs::Error::Exception => Self::read(ctx, ctx.catch()),
            rquickjs::Error::Allocation => Self::message(OUT_OF_MEMORY),
            other => Self::message(&other.to_string()),
        }
    }

    pub fn from_job(ctx: &Ctx<'_>, failed: &JobError) -> Self {
        match failed.into_value(ctx) {
            Ok(value) => Self::read(ctx, value),
            Err(error) => Self::from_engine(ctx, error),
        }
    }

    pub fn read<'js>(ctx: &Ctx<'js>, value: Value<'js>) -> Self {
        // The engine throws a bare null when there is no memory left for an error object.
        if value.is_null() {
            return Self::message(OUT_OF_MEMORY);
        }
        let error = value.as_object().cloned().and_then(Exception::from_object);
        let thrown = match error {
            Some(error) => {
                let text = |property: &str, limit| {
                    let text: Coerced<rquickjs::String> = error.get::<_, Option<_>>(property).ok()??;
                    json::copy(text.0, limit).ok()
                };
                let code = error.get::<_, rquickjs::String>("code").ok();
                Self {
                    line: text("stack", MAX_STACK_BYTES).and_then(|stack| first_script_line(&stack)),
                    code: code.and_then(|code| json::copy(code, MAX_CODE_BYTES).ok()),
                    message: text("message", MAX_MESSAGE_BYTES).unwrap_or_default(),
                }
            }
            None => Self::message(&json::printable(ctx, value, MAX_MESSAGE_BYTES).unwrap_or_default()),
        };
        // Reading properties can run script code that throws again. Nobody waits for that error.
        ctx.catch();
        thrown
    }

    pub fn into_error(self, source_lines: u32, limit_bytes: usize) -> ScriptError {
        if self.code.is_none() && self.message.starts_with(OUT_OF_MEMORY) {
            return ScriptError::OutOfMemory { limit_bytes };
        }
        let last_line = source_lines.max(1);
        let message = if self.line.is_some_and(|line| line > last_line) {
            "the script ends too early, a bracket or brace is not closed".to_owned()
        } else if self.message.is_empty() {
            "the script failed".to_owned()
        } else {
            self.message
        };
        ScriptError::Failed { line: self.line.map(|line| line.min(last_line)), code: self.code, message }
    }
}

/// Stack frames look like `    at name (script.js:3:14)` or `    at script.js:3:14`.
fn first_script_line(stack: &str) -> Option<u32> {
    let (_, rest) = stack.split_once(&format!("{FILE_NAME}:"))?;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_comes_from_the_first_frame_in_the_script() {
        let cases = [
            ("    at add_part (native)\n    at <anonymous> (script.js:7:3)\n    at script.js:9:1\n", Some(7)),
            ("    at script.js:12:40\n", Some(12)),
            ("    at <eval> (native)\n", None),
            ("", None),
            ("script.js:99999999999999", None),
        ];
        for (stack, line) in cases {
            assert_eq!(first_script_line(stack), line, "{stack}");
        }
    }
}
