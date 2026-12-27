use std::{
    sync::mpsc::{self, RecvTimeoutError},
    thread,
    time::{Duration, Instant},
};

use allsmith_script_sandbox::{Limits, run};
use allsmith_session::{Actor, ErrorCode, Session, SessionError};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    AgentTools, CancelFlag, ToolOutput, changes,
    checks::Earlier,
    errors,
    script_host::ScriptHost,
    tool::{Outcome, Tool},
};

const RUN_SCRIPT: &str = "\
Runs JavaScript that calls several tools. All of its changes become one undo step, or none happen when it fails. Use it \
for repeated or calculated geometry.

Every design tool is a function on the global `design`, takes one object with the same arguments, and returns the \
tool's result directly: design.add_part, add_sketch, add_feature, get_topology, check_interference and so on. Leave \
`base_revision` out inside the script. Not available: run_script, route_board, simulate_circuit, get_simulation, \
render_view, render_sheet, undo, redo, import_step, import_kicad, export_file.

The value of a top-level `return` comes back as `result` and must be JSON. Lines from console.log come back as `logs`. A \
failing tool throws an Error with `code` and `message`. There is no network, file access, import or timer. Limits: 30 \
seconds, 256 MB of memory, 256 KB of code.

Errors: SCRIPT_ERROR (`details` has the `line` of your code, and what a failing tool reported), SCRIPT_TIMEOUT, \
SCRIPT_MEMORY.

Example, a row of posts:
const { part } = design.add_part({ name: \"Posts\" });
for (let i = 0; i < 5; i++) {
  const { sketch } = design.add_sketch({ part, plane: { type: \"xy\" }, shapes: [{ type: \"circle\", label: \"post\", \
center: [i * 20, 0], radius: 4 }] });
  design.add_feature({ part, kind: { type: \"extrude\", sketch, distance: 10 + i * 5 } });
}
return part;";

const LABEL: &str = "Agent script";

/// A design call that still runs when the time is up is cut off this much later, so that the
/// script ends because of its own time limit and not because of the call.
const EXTRA_CALL_TIME: Duration = Duration::from_millis(500);

/// How soon a cancel reaches a design call that is still running.
const CANCEL_POLL: Duration = Duration::from_millis(50);

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct RunScript {
    /// The `revision` of the last result you read.
    base_revision: u64,
    /// The body of a function. `await` works too.
    code: String,
}

pub fn tools() -> Vec<Tool> {
    vec![Tool::cancellable("run_script", RUN_SCRIPT, |tools, cancel, arguments| {
        run_script(tools, cancel, arguments, Limits::default())
    })]
}

fn run_script(tools: &AgentTools, cancel: &CancelFlag, arguments: RunScript, limits: Limits) -> Outcome<ToolOutput> {
    let RunScript { base_revision, code } = arguments;
    let session = tools.session();
    let earlier = Earlier::of_project(&session.view());
    let mut failure = None;
    let committed = session.transaction(Actor::Agent, Some(base_revision), LABEL, |transaction| {
        transaction.stop_at(Instant::now() + limits.time + EXTRA_CALL_TIME);
        let mut host = ScriptHost::new(tools.all(), transaction);
        let outcome = passing_on(cancel, session, || run(&code, &mut host, limits, cancel));
        let ScriptHost { logs, refusal, .. } = host;
        outcome.map_err(|error| {
            // Only rolls back. The agent gets the script's own error below.
            let rolled_back = SessionError::new(ErrorCode::Cancelled, error.to_string());
            failure = Some(errors::from_script(&error, logs, refusal));
            rolled_back
        })
    });
    let (output, outcome) = match (committed, failure) {
        (_, Some(failure)) => return Err(failure),
        (committed, None) => committed?,
    };
    let more = vec![("result", output.result), ("logs", json!(output.logs))];
    let view = session.view();
    let mut value = changes::describe(&view.snapshot(), &outcome, more)?;
    earlier.compare(&view, &outcome, &mut value)?;
    Ok(ToolOutput::Json { value })
}

/// Hands a cancel on to the session while `work` runs. The script itself only notices it between its
/// design calls, and one of them can be a long rebuild.
///
/// Belongs inside the script's own transaction, because the session stops whichever is running.
fn passing_on<T>(cancel: &CancelFlag, session: &Session, work: impl FnOnce() -> T) -> T {
    thread::scope(|scope| {
        let (ended, running) = mpsc::channel::<()>();
        scope.spawn(move || {
            while running.recv_timeout(CANCEL_POLL) == Err(RecvTimeoutError::Timeout) {
                if cancel.is_cancelled() {
                    return session.cancel_transaction();
                }
            }
        });
        let outcome = work();
        drop(ended);
        outcome
    })
}

#[cfg(test)]
mod tests {
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };

    use allsmith_kernel_proto::{Kernel, KernelError, KernelRequest, KernelResponse};
    use allsmith_router_client::{RouterError, testing::FakeRouter};
    use allsmith_routing_jobs::RoutingJobs;
    use allsmith_session::{
        HostMode, SessionDeps,
        testing::{FakeKernel, MemoryLibrary, MemoryRepository},
    };
    use allsmith_simulation_jobs::SimulationJobs;
    use allsmith_simulator_client::testing::FakeSimulator;
    use serde_json::Value;

    use super::*;
    use crate::{LazyRenderer, ToolDispatcher, ToolError};

    /// Takes 100 ms for every feature once it is told to be slow.
    #[derive(Default)]
    struct SlowKernel {
        kernel: FakeKernel,
        is_slow: AtomicBool,
    }

    impl Kernel for SlowKernel {
        fn call(&self, request: KernelRequest) -> Result<KernelResponse, KernelError> {
            if self.is_slow.load(Ordering::Relaxed) && matches!(request, KernelRequest::Build { .. }) {
                thread::sleep(Duration::from_millis(100));
            }
            self.kernel.call(request)
        }
    }

    fn open(kernel: Arc<SlowKernel>) -> AgentTools {
        let library = Arc::new(MemoryLibrary::default());
        let deps = SessionDeps { kernel, repository: Arc::new(MemoryRepository::new()), library };
        let session = Arc::new(Session::open(deps, HostMode::App).unwrap());
        let router = FakeRouter::new(|_, _| Err(RouterError::Stopped));
        let jobs = Arc::new(RoutingJobs::new(Arc::clone(&session), Arc::new(router), |_| {}));
        let simulator = Arc::new(FakeSimulator::at_rest(&[]));
        let simulations = Arc::new(SimulationJobs::new(Arc::clone(&session), simulator, |_| {}));
        AgentTools::new(session, jobs, simulations, Arc::new(LazyRenderer::default()))
    }

    fn state(tools: &AgentTools) -> Value {
        json!(*tools.session().snapshot())
    }

    fn fail_within_300_ms(tools: &AgentTools, code: &str) -> ToolError {
        let arguments = RunScript { base_revision: tools.session().snapshot().revision, code: code.to_owned() };
        let limits = Limits { time: Duration::from_millis(300), ..Limits::default() };
        run_script(tools, &CancelFlag::default(), arguments, limits).err().unwrap()
    }

    #[test]
    fn t_script_04_a_script_out_of_time_changes_nothing() {
        let tools = open(Arc::default());
        let before = state(&tools);
        let error = fail_within_300_ms(&tools, "design.add_part({ name: 'a' }); while (true) {}");
        assert_eq!(error.code, "SCRIPT_TIMEOUT", "{error}");
        assert_eq!(state(&tools), before);
    }

    /// Raises the first of twenty posts, which builds all of them again and takes about four seconds.
    const RAISE: &str = "
        const part = design.get_model().parts[0].id;
        const [, { id: feature, kind }] = design.get_model({ item: { type: 'part', id: part } }).features;
        design.edit_feature({ part, feature, kind: { ...kind, distance: 20 } });
    ";

    fn twenty_posts() -> AgentTools {
        let kernel = Arc::new(SlowKernel::default());
        let tools = open(Arc::clone(&kernel));
        let code = "
            const { part } = design.add_part({ name: 'Posts' });
            for (let i = 0; i < 20; i++) {
                const shapes = [{ type: 'circle', label: 'post', center: [i * 20, 0], radius: 4 }];
                const { sketch } = design.add_sketch({ part, plane: { type: 'xy' }, shapes });
                design.add_feature({ part, kind: { type: 'extrude', sketch, distance: 10 } });
            }
        ";
        let arguments = json!({ "base_revision": tools.session().snapshot().revision, "code": code });
        assert!(tools.dispatch("run_script", arguments).is_ok());
        kernel.is_slow.store(true, Ordering::Relaxed);
        tools
    }

    #[test]
    fn t_script_04_a_long_rebuild_ends_with_the_time_of_its_script() {
        let tools = twenty_posts();
        let before = state(&tools);
        let begun = Instant::now();
        let error = fail_within_300_ms(&tools, RAISE);
        assert_eq!(error.code, "SCRIPT_TIMEOUT", "{error}");
        assert!(begun.elapsed() < Duration::from_secs(2), "{:?}", begun.elapsed());
        assert_eq!(state(&tools), before);
    }

    #[test]
    fn t_script_09_a_long_rebuild_ends_when_its_script_is_cancelled() {
        let tools = twenty_posts();
        let before = state(&tools);
        let cancel = CancelFlag::default();
        let arguments = json!({ "base_revision": tools.session().snapshot().revision, "code": RAISE });
        let begun = Instant::now();
        let error = thread::scope(|scope| {
            scope.spawn(|| {
                thread::sleep(Duration::from_millis(300));
                cancel.cancel();
            });
            tools.dispatch_cancellable("run_script", arguments, &cancel).unwrap_err()
        });
        assert_eq!(error.code, "CANCELLED", "{error}");
        assert!(begun.elapsed() < Duration::from_secs(2), "{:?}", begun.elapsed());
        assert_eq!(state(&tools), before);
    }
}
