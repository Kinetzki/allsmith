//! Runs a script on its own thread while the caller's thread serves its design commands.
//!
//! The host stays with the caller because it borrows the open transaction. The separate thread
//! has a stack large enough for the engine's own recursion limit, and the caller can walk away
//! from it when a script sits in a long built-in operation that ignores the stop signal.

use std::{
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    thread,
    time::{Duration, Instant},
};

use serde_json::Value;

use crate::{CancelFlag, HostError, Limits, ScriptError, ScriptOutput, ToolHost, abandoned, engine, stop::StopSignal};

const THREAD_STACK_BYTES: usize = 16 * 1024 * 1024;
const POLL: Duration = Duration::from_millis(50);
/// How long a stopped script gets to notice before the caller stops waiting for it.
const GRACE: Duration = Duration::from_secs(1);

pub enum Event {
    Call { tool: String, arguments: Value },
    Log(String),
    Done(Result<Value, ScriptError>),
}

/// The script thread's end of the conversation.
pub struct HostLink {
    pub events: Sender<Event>,
    pub replies: Receiver<Result<Value, HostError>>,
}

/// Runs `source` in a fresh context. The caller rolls back any design changes on error.
pub fn run(
    source: &str,
    host: &mut dyn ToolHost,
    limits: Limits,
    cancel: &CancelFlag,
) -> Result<ScriptOutput, ScriptError> {
    if source.len() > limits.source_bytes {
        return Err(ScriptError::SourceTooLarge { limit: limits.source_bytes });
    }
    if abandoned::too_many() {
        return Err(failed("earlier scripts are still being stopped, try again shortly"));
    }
    let stop = StopSignal::new(limits, cancel.clone());
    let (event_sender, events) = mpsc::channel();
    let (replies, reply_receiver) = mpsc::channel();

    let script = engine::Script {
        source: source.to_owned(),
        tools: host.tools(),
        tools_elsewhere: host.tools_elsewhere(),
        limits,
        stop: stop.clone(),
    };
    let link = HostLink { events: event_sender.clone(), replies: reply_receiver };
    let thread = thread::Builder::new()
        .name("agent-script".to_owned())
        .stack_size(THREAD_STACK_BYTES)
        .spawn(move || {
            let outcome = engine::run(&script, link);
            // Nobody listens any more when the caller gave up on this script.
            let _ = event_sender.send(Event::Done(outcome));
        })
        .map_err(|_| failed("the script engine could not be started"))?;

    serve(host, &events, &replies, &stop, cancel).unwrap_or_else(|reason| {
        abandoned::keep(thread);
        Err(reason)
    })
}

/// The outer error means that the script did not react to the stop signal.
fn serve(
    host: &mut dyn ToolHost,
    events: &Receiver<Event>,
    replies: &Sender<Result<Value, HostError>>,
    stop: &StopSignal,
    cancel: &CancelFlag,
) -> Result<Result<ScriptOutput, ScriptError>, ScriptError> {
    let mut logs = Vec::new();
    let mut stopped_at: Option<Instant> = None;
    loop {
        if host.is_cancelled() {
            cancel.cancel();
        }
        match events.recv_timeout(POLL) {
            Ok(Event::Call { tool, arguments }) => {
                let reply = match stop.reason() {
                    Some(reason) => Err(HostError { code: "STOPPED".to_owned(), message: reason.to_string() }),
                    None => host.call(&tool, arguments),
                };
                if replies.send(reply).is_err() {
                    return Ok(Err(failed("the script engine stopped unexpectedly")));
                }
            }
            Ok(Event::Log(line)) => {
                host.log(&line);
                logs.push(line);
            }
            Ok(Event::Done(outcome)) => return Ok(outcome.map(|result| ScriptOutput { result, logs })),
            Err(RecvTimeoutError::Timeout) => {
                if let Some(reason) = stop.reason()
                    && stopped_at.get_or_insert_with(Instant::now).elapsed() >= GRACE
                {
                    return Err(reason);
                }
            }
            Err(RecvTimeoutError::Disconnected) => return Ok(Err(failed("the script engine stopped unexpectedly"))),
        }
    }
}

fn failed(message: &str) -> ScriptError {
    ScriptError::Failed { line: None, code: None, message: message.to_owned() }
}
