//! Turns every failure into the code and message an agent acts on.

use std::fmt::Display;

use allsmith_renderer::RenderError;
use allsmith_script_sandbox::ScriptError;
use allsmith_session::{ErrorCode, SessionError};
use serde_json::{Value, json};

use crate::ToolError;

pub fn error(code: &str, message: impl Into<String>) -> ToolError {
    ToolError { code: code.to_owned(), message: message.into(), details: Value::Null }
}

pub fn invalid(message: impl Into<String>) -> ToolError {
    error("INVALID_ARGS", message)
}

pub fn unknown_tool() -> ToolError {
    error("UNKNOWN_TOOL", "there is no tool with this name")
}

/// Of a list of edits, says which one was refused.
pub fn in_edit(index: usize, refused: ToolError) -> ToolError {
    ToolError { message: format!("edits[{index}]: {}", refused.message), ..refused }
}

/// The cause goes to the log only, because it may name files outside the project.
pub fn internal(cause: impl Display) -> ToolError {
    tracing::error!(%cause, "a tool failed unexpectedly");
    error("INTERNAL", "The app hit an unexpected problem. Nothing was changed.")
}

impl From<SessionError> for ToolError {
    fn from(failure: SessionError) -> Self {
        let SessionError { code, message, details } = failure;
        let message = match (code, advice(code)) {
            // The original names the path as the system sees it.
            (ErrorCode::PathOutsideProject, Some(advice)) => advice.to_owned(),
            (_, Some(advice)) => format!("{}. {advice}", capitalized(message.trim_end_matches('.'))),
            (_, None) => message,
        };
        Self { code: code_name(code), message, details }
    }
}

pub fn code_name(code: ErrorCode) -> String {
    match serde_json::to_value(code) {
        Ok(Value::String(name)) => name,
        _ => "INTERNAL".to_owned(),
    }
}

/// Leaves a text alone that begins with a name, such as a path.
fn capitalized(text: &str) -> String {
    let is_word = text.split(' ').next().is_some_and(|word| word.chars().all(|c| c.is_ascii_lowercase()));
    let mut rest = text.chars();
    match rest.next() {
        Some(first) if is_word => first.to_ascii_uppercase().to_string() + rest.as_str(),
        _ => text.to_owned(),
    }
}

/// What an agent can do about it.
fn advice(code: ErrorCode) -> Option<&'static str> {
    Some(match code {
        ErrorCode::StaleRevision => {
            "Call get_model, check that your change still makes sense, and repeat it with the new revision"
        }
        ErrorCode::BuildFailed => {
            "Nothing was changed. The geometry is impossible with these values, so use a smaller size or another shape"
        }
        ErrorCode::SketchConflict => "Nothing was changed. Remove or change one of the constraints in the details",
        ErrorCode::JointCycle => "Nothing was changed. Each instance can be the child of one chain of joints only",
        ErrorCode::RefLost | ErrorCode::RefAmbiguous => {
            "Nothing was changed. Call get_topology and use a reference from its current output"
        }
        ErrorCode::KernelCrash | ErrorCode::KernelTimeout => {
            "Nothing was changed. The geometry engine was restarted, so try simpler input"
        }
        ErrorCode::PathOutsideProject => {
            "The path is not allowed. Use a path inside the project folder, relative to it, that is not one of the \
             project's own files"
        }
        ErrorCode::FileExists => "Choose another name or set overwrite to true",
        ErrorCode::ReferenceTaken => "Nothing was changed. Use another reference, or leave it out to get a free one",
        ErrorCode::AmbiguousPin => "Nothing was changed. Use the number of the pin you mean",
        ErrorCode::NetsWouldJoin => {
            "Nothing was changed. If they are meant to be one net, put a `rename_net` with `joins` true in front of this \
             edit in the same call"
        }
        ErrorCode::RuleBroken => {
            "Nothing was changed. The details name what is in the way, how far away it is and how far it has to be"
        }
        ErrorCode::BoardHasProblems => {
            "Nothing was written. The details list the first errors, get_problems all of them"
        }
        ErrorCode::BoardBusy => {
            "Nothing was changed. Wait with route_board until the router is done, or stop it. Everything else in the \
             project can be changed meanwhile"
        }
        ErrorCode::RouterBusy => "Nothing was changed. Wait for the job in the details with route_board, or stop it",
        ErrorCode::RouterFailed | ErrorCode::RouterBadResult => {
            "Nothing was changed. Starting it once more can help, otherwise lay the tracks with edit_board"
        }
        ErrorCode::RouterUnavailable => "Nothing was changed. Lay the tracks with edit_board",
        ErrorCode::SetupInvalid => {
            "Correct the test setup and call again. get_circuit lists the nets and pins, and edit_circuit changes a \
             saved one with `set_test_setup`"
        }
        ErrorCode::ModelRefused => {
            "Nothing was changed. The details show the statement. Another file of the manufacturer can work, or \
             `data_sheet` with the values that matter"
        }
        ErrorCode::PinsUnmatched => {
            "Nothing was changed. Call again with `pins`. The details list the pins of the model and of the component, \
             and the pairs that are clear"
        }
        ErrorCode::NothingToSimulate => {
            "Give resistors, capacitors and inductors values such as 4k7 or 100n with edit_circuit, and other parts \
             models with add_simulation_model"
        }
        ErrorCode::TooManySteps => "Ask for a shorter time, a longer step or fewer points",
        ErrorCode::NoSolution => {
            "The details name the places. Look there for sources that contradict each other, and for coils straight \
             between the two ends of a source. If it came to a stop after a while, a capacitor of 10p at these nets can \
             help, because models from files often lack the small capacitances of real parts"
        }
        ErrorCode::SimulatorBusy => "Wait for one of them with simulate_circuit, or stop it",
        ErrorCode::SimulatorFailed => {
            "If it was too large, ask for a shorter time, longer steps or fewer runs, because it would be again. \
             Otherwise starting it once more can help"
        }
        ErrorCode::SimulatorUnavailable => "Ask the user to install allsmith again. All other tools still work",
        ErrorCode::RecoveryPending => {
            "Nothing was changed. In the app restore_project brings that work back, and the user can discard it"
        }
        ErrorCode::UnsavedWork => {
            "Nothing was changed. Call save_project if the user agrees. A router that still works counts as well: wait \
             for it with route_board, or stop it"
        }
        ErrorCode::NotAllowed => "Nothing was changed. Ask the user to do it in the app",
        ErrorCode::Locked => "Nothing was changed. The user keeps this in its place",
        ErrorCode::NoOutline => "Give the board an outline with edit_board",
        ErrorCode::ExternalChangeConflict => {
            "Nothing was changed. Call get_model to read the files as they are now, and repeat the change with the new \
             revision"
        }
        _ => return None,
    })
}

pub fn from_render(failure: RenderError) -> ToolError {
    match failure {
        RenderError::BadSize { .. } => invalid(failure.to_string()),
        RenderError::Unavailable(_)
        | RenderError::Failed(_)
        | RenderError::BadMesh { .. }
        | RenderError::BadScene(_) => {
            tracing::error!(cause = %failure, "a view could not be rendered");
            error("RENDER_UNAVAILABLE", "This computer cannot render pictures right now. All other tools still work.")
        }
    }
}

/// `refusal` is the last error that a tool gave the script, which may be the one that ended it.
pub fn from_script(failure: &ScriptError, logs: Vec<String>, refusal: Option<ToolError>) -> ToolError {
    let (code, mut details) = match failure {
        ScriptError::SourceTooLarge { .. } => ("INVALID_ARGS", json!({})),
        ScriptError::Failed { line, code, .. } => {
            ("SCRIPT_ERROR", json!({ "line": line, "cause": code, "logs": logs }))
        }
        ScriptError::Timeout { .. } => ("SCRIPT_TIMEOUT", json!({ "logs": logs })),
        ScriptError::OutOfMemory { .. } => ("SCRIPT_MEMORY", json!({ "logs": logs })),
        ScriptError::Cancelled => ("CANCELLED", json!({ "logs": logs })),
    };
    if let ScriptError::Failed { code: Some(cause), message, .. } = failure
        && let Some(refusal) = refusal.filter(|refusal| refusal.code == *cause && refusal.message.starts_with(message))
        && let (Value::Object(details), Value::Object(more)) = (&mut details, refusal.details)
    {
        for (name, value) in more {
            details.entry(name).or_insert(value);
        }
    }
    let mut message = capitalized(&failure.to_string());
    if !message.contains("Nothing was changed") {
        message = format!("{}. Nothing was changed", message.trim_end_matches('.'));
    }
    ToolError { code: code.to_owned(), message, details }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t_tools_04_paths_outside_the_project_are_not_repeated() {
        let failure = SessionError::new(ErrorCode::PathOutsideProject, r"C:\Users\someone\secret.step is outside");
        let error = ToolError::from(failure);
        assert_eq!(error.code, "PATH_OUTSIDE_PROJECT");
        assert!(!error.message.contains("someone"), "{}", error.message);
        assert!(!internal(r"C:\Users\someone").message.contains("someone"));
        let render = from_render(RenderError::Failed(r"C:\Users\someone\driver.dll".into()));
        assert_eq!(render.code, "RENDER_UNAVAILABLE");
        assert!(!render.message.contains("someone"));
    }

    #[test]
    fn t_tools_04_session_errors_keep_code_and_details() {
        let failure = SessionError::new(ErrorCode::StaleRevision, "the project is at revision 7")
            .with_details(json!({ "current_revision": 7 }));
        let error = ToolError::from(failure);
        assert_eq!((error.code.as_str(), &error.details), ("STALE_REVISION", &json!({ "current_revision": 7 })));
        assert!(error.message.starts_with("The project is at revision 7. "), "{}", error.message);
        let plain = ToolError::from(SessionError::new(ErrorCode::NothingToUndo, "there is nothing to undo"));
        assert_eq!((plain.code.as_str(), plain.message.as_str()), ("NOTHING_TO_UNDO", "there is nothing to undo"));
    }

    #[test]
    fn script_failures_map_to_their_codes() {
        let limit = std::time::Duration::from_secs(30);
        let failed = ScriptError::Failed { line: Some(3), code: Some("BUILD_FAILED".into()), message: "no".into() };
        for (failure, code) in [
            (ScriptError::SourceTooLarge { limit: 1 }, "INVALID_ARGS"),
            (failed.clone(), "SCRIPT_ERROR"),
            (ScriptError::Timeout { limit }, "SCRIPT_TIMEOUT"),
            (ScriptError::OutOfMemory { limit_bytes: 1 }, "SCRIPT_MEMORY"),
            (ScriptError::Cancelled, "CANCELLED"),
        ] {
            assert_eq!(from_script(&failure, vec![], None).code, code);
        }
        let error = from_script(&failed, vec!["one".into()], None);
        assert_eq!(error.message, "Line 3: no. Nothing was changed");
        assert_eq!(error.details, json!({ "line": 3, "cause": "BUILD_FAILED", "logs": ["one"] }));
    }

    #[test]
    fn a_failed_script_passes_on_what_the_tool_said() {
        let conflict = SessionError::new(ErrorCode::SketchConflict, "the constraints contradict each other")
            .with_details(json!({ "constraints": ["a"], "line": "not the script's" }));
        let refusal = ToolError::from(conflict);
        let failed = |message: &str| ScriptError::Failed {
            line: Some(3),
            code: Some("SKETCH_CONFLICT".into()),
            message: message.to_owned(),
        };
        let error = from_script(&failed(&refusal.message), vec![], Some(refusal.clone()));
        assert_eq!(error.message.matches("Nothing was changed").count(), 1, "{}", error.message);
        let expected = json!({ "line": 3, "cause": "SKETCH_CONFLICT", "logs": [], "constraints": ["a"] });
        assert_eq!(error.details, expected);
        let other = from_script(&failed("thrown by the script itself"), vec![], Some(refusal));
        assert!(other.details.get("constraints").is_none(), "{}", other.details);
    }

    #[test]
    fn names_at_the_start_of_a_message_stay_as_they_are() {
        for (given, shown) in [
            ("the fillet is too large", "The fillet is too large"),
            ("out/box.step already exists", "out/box.step already exists"),
            ("box.step already exists", "box.step already exists"),
            ("Extrude 1 failed", "Extrude 1 failed"),
            ("", ""),
        ] {
            assert_eq!(capitalized(given), shown);
        }
    }
}
