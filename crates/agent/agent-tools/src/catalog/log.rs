//! What the program has written down about its work.

use std::path::Path;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    AgentTools, ToolOutput, errors,
    host::Run,
    paths,
    tool::{Outcome, Tool},
};

const GET_LOG: &str = "\
Shows the log of allsmith, oldest entry first: every tool call with its code and duration, and what went wrong inside. \
Use it when an error such as INTERNAL does not say why, or when something takes long.

Each entry has its time in UTC, its level and the part of allsmith that wrote it. `<project>` stands for the project's \
folder, `<path>` for any other place on this computer. The reply holds the latest entries that fit, and `total` counts \
all that match. If there are older ones, `next_skip` is the `skip` that shows them.

The app keeps the log of the run before, too: `previous_run` tells what happened before a crash.

Example: get_log {only_warnings: true}";

const USUAL: usize = 100;
const MOST: usize = 500;
const MAX_BYTES: usize = 30_000;
const MAX_ENTRY_CHARS: usize = 2_000;
const LEVELS: [&str; 5] = ["ERROR", "WARN", "INFO", "DEBUG", "TRACE"];

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct GetLog {
    /// How many, 1 to 500. 100 when left out.
    entries: Option<usize>,
    /// Leaves out this many of the latest.
    #[serde(default)]
    skip: usize,
    /// Errors, too.
    #[serde(default)]
    only_warnings: bool,
    #[serde(default)]
    previous_run: bool,
}

pub fn tools() -> Vec<Tool> {
    vec![Tool::app("get_log", GET_LOG, get_log).read_only()]
}

fn get_log(tools: &AgentTools, arguments: GetLog) -> Outcome<ToolOutput> {
    let GetLog { entries, skip, only_warnings, previous_run } = arguments;
    let most = entries.unwrap_or(USUAL);
    if !(1..=MOST).contains(&most) {
        return Err(errors::invalid(format!("entries must be from 1 to {MOST}")));
    }
    let host = tools.host()?;
    let run = if previous_run { Run::Previous } else { Run::Current };
    let log = host.log(run).map_err(|cause| {
        tracing::error!(%cause, "the log cannot be read");
        errors::error("LOG_UNAVAILABLE", "The log cannot be read right now. All other tools still work.")
    })?;
    let missing = if previous_run { "There is no log of an earlier run." } else { "This run has no log." };
    let log = log.ok_or_else(|| errors::error("NOT_FOUND", missing))?;
    let mut wanted = entries_of(&log);
    wanted.retain(|entry| !only_warnings || matches!(entry.level, "WARN" | "ERROR"));
    let total = wanted.len();
    wanted.truncate(total.saturating_sub(skip));
    let shown = latest(&wanted, most, host.folder());
    let next = skip + shown.len();
    let mut value = json!({ "total": total, "entries": shown });
    if next < total {
        value["next_skip"] = json!(next);
    }
    Ok(ToolOutput::Json { value })
}

struct Entry<'a> {
    level: &'a str,
    text: &'a str,
}

/// An entry begins with its time and goes on until the next one. The rest of one that is cut off in front is left out.
fn entries_of(log: &str) -> Vec<Entry<'_>> {
    let mut begun: Vec<(usize, &str)> = Vec::new();
    let mut at = 0;
    for line in log.split_inclusive('\n') {
        begun.extend(level(line).map(|level| (at, level)));
        at += line.len();
    }
    let ends = begun.iter().skip(1).map(|(at, _)| *at).chain([log.len()]);
    begun.iter().zip(ends).map(|((at, level), end)| Entry { level, text: log[*at..end].trim_end() }).collect()
}

fn level(line: &str) -> Option<&str> {
    let mut words = line.split_whitespace();
    let (time, level) = (words.next()?.as_bytes(), words.next()?);
    let is_time = time.len() >= 20 && time[4] == b'-' && time[10] == b'T' && time.ends_with(b"Z");
    (is_time && LEVELS.contains(&level)).then_some(level)
}

/// The oldest of them first.
fn latest(entries: &[Entry<'_>], most: usize, project: &Path) -> Vec<String> {
    let mut room = MAX_BYTES;
    let mut shown = Vec::new();
    for entry in entries.iter().rev().take(most) {
        let text = shortened(&paths::hidden(entry.text, project));
        let Some(rest) = room.checked_sub(text.len()) else { break };
        room = rest;
        shown.push(text);
    }
    shown.reverse();
    shown
}

fn shortened(text: &str) -> String {
    match text.char_indices().nth(MAX_ENTRY_CHARS) {
        Some((end, _)) => format!("{} …", &text[..end]),
        None => text.to_owned(),
    }
}
