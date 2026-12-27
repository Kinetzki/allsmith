//! The simulator.

use allsmith_electronics_model::{NetName, Quantity, TestSetup};
use allsmith_ids::{CircuitId, JobId, TestSetupId};
use allsmith_session::{Actor, ErrorCode, SessionError};
use allsmith_simulation_jobs::{
    Curve, CurvesRequest, JobState, Recorded, Setup, Shown, ShownCurves, SimulationReport, SimulationRequest,
    SimulationResults,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    AgentTools, CancelFlag, ToolOutput,
    changes::to_json,
    errors, pages,
    tool::{Outcome, Tool},
    waiting,
};

const SIMULATE_CIRCUIT: &str = "\
Calculates the voltages and currents in a schematic, as SPICE does. It changes nothing.

Start with `circuit` and `test_setup`: its sources and loads, what to calculate and to measure. Or with `saved_setup` \
from get_circuit; the user sees that result, too. Nets are named as in get_circuit, {pin: \"U1.3\"} is the net of a \
pin. Quantities are plain numbers in V, A, Ω, s and Hz.

The reply comes after 40 seconds or `wait_seconds` at the latest. While `state` is `waiting` or `running`, call again \
with only its `job` to wait on, or with `stop` to give it up.

Each measurement has its `value`, or `no_value` with the reason, and `passed` tells whether it keeps to its limits. \
get_simulation shows the curves. With a `variation` there are several `runs`, and a `spread` with the lowest and \
highest value takes the place of `value`. Tolerances tried like this prove nothing.

Resistors, capacitors and inductors take their `value`, such as 4k7. Other parts need a model from \
add_simulation_model, or they are left out. A load can stand in for them.

Read `rests_on` before you trust a result. A measurement near a part in `left_out` names it in `without`. `models` says \
where the others come from: `generic` ones are only typical, and `lacks` says what one does without. Parts in \
`old_models` got another value, but still behave like the old part. Nothing holds the nets in `held`, so their voltages \
mean nothing. With `at_rest` \"unconfirmed\", the circuit may not get into this state by itself. `less_exact` counts \
runs with a coarser accuracy: quick changes of less than 10 pC can be off.

5 V switched on at VIN, and OUT has to be above 3 V after 1 ms:
simulate_circuit {circuit: \"<uuid>\", test_setup: {sources: [{name: \"supply\", plus: {net: \"VIN\"}, gives: {voltage: \
{type: \"constant\", value: 5}}}], calculation: {type: \"over_time\", duration: 0.005, start: \"from_zero\"}, \
measurements: [{name: \"after 1 ms\", of: {voltage: {plus: {net: \"OUT\"}}}, value: {type: \"at_time\", time: 0.001}, \
at_least: 3}]}}";

const GET_SIMULATION: &str = "\
Shows the curves of a finished simulation by the `job` that simulate_circuit named, or the latest of a saved test setup, \
also when the user has started it: the voltages of nets, and the currents into those pins that the test setup lists in \
`currents`. `outdated` says that the circuit or the test setup has changed since.

A curve is a list of points, each with its time in seconds or its frequency in hertz, and its value. It has at most 200, \
but every highest and lowest point is among them. For more detail ask for a part with `from` and `to`. Over frequency \
each net has two curves, in dB and as an angle in degrees, both compared with the input. At rest there is only one \
`value`. `held` marks a net that nothing holds at a voltage, so its curve means nothing.

Of a simulation with several runs, each curve says its `run`. `runs` picks some of them. With tolerances only the first \
run, which is as drawn, and those with a lowest or highest value have curves.

What does not fit into the reply is named in `not_shown`. Ask for fewer nets, runs or `points`.

Example: get_simulation {job: \"<uuid>\", nets: [\"OUT\"], from: 0.001, to: 0.002}";

/// So that all of them fit into a reply (A325).
const MOST_MEASUREMENTS: usize = 100;
/// For each curve (A325).
const MOST_POINTS: usize = 200;
/// Two ends, and a highest and lowest point between them.
const FEWEST_POINTS: usize = 4;
/// What can be long in the `runs` of a report, the most important first.
const LONG_LISTS: [&str; 3] = ["/values", "/tolerances/influences", "/failures"];

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct SimulateCircuit {
    /// Starts a simulation of this circuit.
    circuit: Option<CircuitId>,
    /// Only to start a simulation. It is used once and not saved.
    test_setup: Option<TestSetup>,
    /// The id of one that is saved with the circuit. It takes the place of `test_setup`.
    saved_setup: Option<TestSetupId>,
    /// The simulation to wait for or to stop.
    job: Option<JobId>,
    /// Only with `job`.
    #[serde(default)]
    stop: bool,
    /// 40 when left out, which is the most.
    wait_seconds: Option<u64>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct GetSimulation {
    job: Option<JobId>,
    /// Only with `saved_setup`.
    circuit: Option<CircuitId>,
    /// Its latest result takes the place of `job`.
    saved_setup: Option<TestSetupId>,
    /// Everything that was recorded is shown when both `nets` and `currents` are left out.
    #[serde(default)]
    nets: Vec<NetName>,
    /// Pins such as `R1.1`.
    #[serde(default)]
    currents: Vec<String>,
    /// Their numbers. All that have curves are shown when it is left out.
    #[serde(default)]
    runs: Vec<usize>,
    /// Shows only what comes after this time or frequency.
    from: Option<Quantity>,
    /// Shows only what comes before this time or frequency.
    to: Option<Quantity>,
    /// For each curve. 200 when left out, which is the most.
    points: Option<usize>,
}

pub fn tools() -> Vec<Tool> {
    vec![
        Tool::cancellable("simulate_circuit", SIMULATE_CIRCUIT, simulate_circuit).read_only(),
        Tool::app("get_simulation", GET_SIMULATION, get_simulation).read_only(),
    ]
}

fn simulate_circuit(tools: &AgentTools, cancel: &CancelFlag, arguments: SimulateCircuit) -> Outcome<ToolOutput> {
    let SimulateCircuit { circuit, test_setup, saved_setup, job, stop, wait_seconds } = arguments;
    let simulations = tools.simulations();
    let longest = waiting::longest(wait_seconds)?;
    let start = |circuit, setup| simulations.start(SimulationRequest { actor: Actor::Agent, circuit, setup });
    let job = match (circuit, test_setup, saved_setup, job) {
        (Some(circuit), Some(sent), None, None) if !stop => {
            if sent.measurements.len() > MOST_MEASUREMENTS {
                return Err(errors::invalid(format!("test_setup.measurements: at most {MOST_MEASUREMENTS} at once")));
            }
            start(circuit, Setup::Sent(sent.into()))?.job
        }
        (Some(circuit), None, Some(saved), None) if !stop => start(circuit, Setup::Saved(saved))?.job,
        (None, None, None, Some(job)) => job,
        _ => {
            let message = "give `circuit` with `test_setup` or `saved_setup` to start a simulation, or only `job` to \
                           wait for it or to stop it";
            return Err(errors::invalid(message));
        }
    };
    if stop {
        simulations.stop(job)?;
    }
    let wait = |longest| simulations.wait(job, longest);
    shown(waiting::until_over(longest, cancel, wait, |report| report.state.is_over())?)
}

fn shown(report: SimulationReport) -> Outcome<ToolOutput> {
    if let JobState::Failed { error } = report.state {
        return Err(error.into());
    }
    let mut value = to_json(&report)?;
    // A test setup of the user can have more.
    let measurements = value.get_mut("measurements").and_then(Value::as_array_mut);
    if let Some(measurements) = measurements.filter(|all| all.len() > MOST_MEASUREMENTS) {
        let not_shown = measurements.split_off(MOST_MEASUREMENTS).len();
        value["measurements_not_shown"] = json!(not_shown);
    }
    value["rests_on"]["left_out"] = pages::first_if_any(&report.rests_on.left_out)?;
    value["rests_on"]["models"] = pages::first_if_any(&report.rests_on.models)?;
    value["rests_on"]["held"] = pages::first_if_any(&report.rests_on.held)?;
    value["rests_on"]["old_models"] = pages::first_if_any(&report.rests_on.old_models)?;
    if report.runs.is_some() {
        shorten_runs(&mut value);
    }
    Ok(ToolOutput::Json { value })
}

fn shorten_runs(value: &mut Value) {
    // One for each measurement that is shown.
    if let Some(Value::Array(influences)) = value.pointer_mut("/runs/tolerances/influences") {
        influences.truncate(MOST_MEASUREMENTS);
    }
    let swept = value.pointer_mut("/runs/values").and_then(Value::as_array_mut);
    for run in swept.into_iter().flatten() {
        if let Some(Value::Array(numbers)) = run.get_mut("measured") {
            numbers.truncate(MOST_MEASUREMENTS);
        }
    }
    let runs = &mut value["runs"];
    let long: Vec<(&str, Vec<Value>)> = LONG_LISTS
        .into_iter()
        .filter_map(|place| Some((place, std::mem::take(runs.pointer_mut(place)?.as_array_mut()?))))
        .collect();
    for (place, items) in long {
        let total = items.len();
        let shown = pages::fitting(value, items);
        let not_shown = total - shown.len();
        let runs = &mut value["runs"];
        *runs.pointer_mut(place).expect("it was taken from there") = Value::Array(shown);
        if not_shown > 0 {
            let name = place.rsplit('/').next().unwrap_or(place);
            runs[format!("{name}_not_shown")] = json!(not_shown);
        }
    }
}

fn get_simulation(tools: &AgentTools, arguments: GetSimulation) -> Outcome<ToolOutput> {
    let GetSimulation { job, circuit, saved_setup, nets, currents, runs, from, to, points } = arguments;
    let points = points.unwrap_or(MOST_POINTS);
    if !(FEWEST_POINTS..=MOST_POINTS).contains(&points) {
        return Err(errors::invalid(format!("points: from {FEWEST_POINTS} to {MOST_POINTS}")));
    }
    let simulations = tools.simulations();
    let (job, mut value) = match (job, circuit, saved_setup) {
        (Some(job), None, None) => (job, json!({ "job": job })),
        (None, Some(circuit), Some(setup)) => {
            let SimulationResults { latest, is_outdated, .. } = simulations.results(circuit, setup)?;
            let missing = || errors::error("NOT_FOUND", "nobody has simulated it yet. Start it with simulate_circuit");
            let SimulationReport { job, actor, revision, .. } = latest.ok_or_else(missing)?;
            (job, json!({ "job": job, "actor": actor, "revision": revision, "outdated": is_outdated }))
        }
        _ => return Err(errors::invalid("give either `job`, or `circuit` with `saved_setup`")),
    };
    let request = CurvesRequest { of: recorded(nets, currents), runs, part: part(from, to), points };
    let ShownCurves { axis, curves, missing, missing_runs } = simulations.curves(job, &request)?;
    let missing = missing.into_iter().map(|curve| curve.reason);
    let missing_runs =
        missing_runs.into_iter().map(|run| format!("run {run} has no curves; leave `runs` out to see which have"));
    let reasons: Vec<String> = missing.chain(missing_runs).collect();
    if !reasons.is_empty() {
        return Err(SessionError::new(ErrorCode::NotFound, reasons.join("; ")).into());
    }

    let names: Vec<Value> = curves.iter().map(name).collect::<Outcome<_>>()?;
    value["axis"] = json!(axis);
    let curves = curves.into_iter().map(|curve| to_json(&rounded(curve))).collect::<Outcome<_>>()?;
    let curves = pages::fitting(&value, curves);
    value["not_shown"] = pages::first_if_any(&names[curves.len()..])?;
    value["curves"] = Value::Array(curves);
    Ok(ToolOutput::Json { value })
}

pub fn recorded(nets: Vec<NetName>, currents: Vec<String>) -> Vec<Recorded> {
    nets.into_iter().map(Recorded::Net).chain(currents.into_iter().map(Recorded::Current)).collect()
}

/// None when it has neither a beginning nor an end.
pub fn part(from: Option<Quantity>, to: Option<Quantity>) -> Option<[f64; 2]> {
    let is_part = from.is_some() || to.is_some();
    is_part.then(|| [from.map_or(0.0, Quantity::get), to.map_or(f64::MAX, Quantity::get)])
}

fn name(curve: &Curve) -> Outcome {
    let mut name = to_json(&curve.of)?;
    name["unit"] = to_json(&curve.unit)?;
    if let Some(run) = curve.run {
        name["run"] = json!(run);
    }
    Ok(name)
}

/// Places keep more digits, so that points close to each other stay apart.
fn rounded(curve: Curve) -> Curve {
    let shown = match curve.shown {
        Shown::Value(value) => Shown::Value(digits(value, 6)),
        Shown::Points(points) => {
            Shown::Points(points.into_iter().map(|[place, value]| [digits(place, 9), digits(value, 6)]).collect())
        }
    };
    Curve { shown, ..curve }
}

fn digits(value: f64, count: usize) -> f64 {
    format!("{value:.*e}", count - 1).parse().unwrap_or(value)
}
