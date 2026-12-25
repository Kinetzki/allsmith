//! The automatic router.

use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};

use allsmith_doc_model::BoardId;
use allsmith_electronics_model::NetName;
use allsmith_ids::JobId;
use allsmith_routing_jobs::{JobState, RouteRequest, RoutingJobs, RoutingReport};
use allsmith_session::Actor;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    AgentTools, CancelFlag, ToolOutput,
    changes::to_json,
    errors, pages,
    tool::{Outcome, Tool},
};

const ROUTE_BOARD: &str = "\
Lets the automatic router lay tracks and vias on a board. It works in rounds of 20 seconds and ends by itself when \
nothing is left to do, when it gets no further, or after 10 minutes.

To start, give `board` and `base_revision`, and `nets` for only some of the nets. The reply names the `job`. It comes \
when the job is over, but after 40 seconds at the latest, or after `wait_seconds`. While `state` is `running`, call \
again with only `job` to wait on. With `stop` the job ends now and keeps the last finished round.

Meanwhile the board and its schematic cannot be changed, everything else can. The result is one change, and `revision` \
is the one that it led to. Tracks and vias that were there before stay as they are.

`open_connections` counts what is still open among the nets to route. `left_out` counts pieces that would have broken a \
rule, `unplaced` lists components without a place: give them one first. Set the net classes before you route, because \
widths and distances come from them. Check the result with get_problems.

Examples: route_board {board: \"<uuid>\", base_revision: 12}, then route_board {job: \"<uuid>\"}, or to end it \
route_board {job: \"<uuid>\", stop: true}";

/// So that the reply is there before clients give up.
const LONGEST_WAIT: u64 = 40;

/// How soon a call that was cancelled ends. The job goes on (A173).
const PAUSE: Duration = Duration::from_millis(100);

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct RouteBoard {
    /// Starts a job for this board.
    board: Option<BoardId>,
    /// Only to start a job.
    base_revision: Option<u64>,
    /// Only to start a job. All with open connections when left out.
    nets: Option<BTreeSet<NetName>>,
    /// The job to wait for or to stop.
    job: Option<JobId>,
    /// Only with `job`.
    #[serde(default)]
    stop: bool,
    /// 40 when left out, which is the most.
    wait_seconds: Option<u64>,
}

pub fn tools() -> Vec<Tool> {
    vec![Tool::cancellable("route_board", ROUTE_BOARD, route_board)]
}

fn route_board(tools: &AgentTools, cancel: &CancelFlag, arguments: RouteBoard) -> Outcome<ToolOutput> {
    let RouteBoard { board, base_revision, nets, job, stop, wait_seconds } = arguments;
    let jobs = tools.jobs();
    let longest = wait_seconds.unwrap_or(LONGEST_WAIT);
    if longest > LONGEST_WAIT {
        return Err(errors::invalid(format!("wait_seconds: at most {LONGEST_WAIT}, then call again with the job")));
    }
    let job = match (board, job) {
        (Some(board), None) if !stop => {
            jobs.start(RouteRequest { actor: Actor::Agent, base_revision, board, nets })?.job
        }
        (None, Some(job)) if base_revision.is_none() && nets.is_none() => job,
        _ => {
            let message = "give `board` and `base_revision` to start a job, or only `job` to wait for it or to stop it";
            return Err(errors::invalid(message));
        }
    };
    if stop {
        jobs.stop(job)?;
    }
    shown(wait(jobs, job, Duration::from_secs(longest), cancel)?)
}

fn wait(jobs: &RoutingJobs, job: JobId, longest: Duration, cancel: &CancelFlag) -> Outcome<RoutingReport> {
    let start = Instant::now();
    loop {
        let report = jobs.wait(job, PAUSE.min(longest.saturating_sub(start.elapsed())))?;
        if report.state.is_over() || start.elapsed() >= longest || cancel.is_cancelled() {
            return Ok(report);
        }
    }
}

fn shown(report: RoutingReport) -> Outcome<ToolOutput> {
    if let JobState::Failed { error } = report.state {
        return Err(error.into());
    }
    let mut value = to_json(&report)?;
    value["unplaced"] = if report.unplaced.is_empty() { json!([]) } else { pages::first_of(&report.unplaced)? };
    Ok(ToolOutput::Json { value })
}
