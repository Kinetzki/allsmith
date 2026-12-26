//! The simulator.

use allsmith_electronics_model::{NetName, Quantity, TestSetup};
use allsmith_ids::{CircuitId, JobId};
use allsmith_session::Actor;
use allsmith_simulation_jobs::{
    Curve, CurvesRequest, JobState, Recorded, Shown, ShownCurves, SimulationReport, SimulationRequest,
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
Calculates the voltages and currents in a schematic, as SPICE does. It changes nothing in the project.

To start, give `circuit` and `test_setup`: the sources that supply the circuit, other loads, what to calculate and what \
to measure. Names of nets are those of get_circuit, and {pin: \"U1.3\"} is the net of a pin. All quantities are plain \
numbers in volts, amperes, ohms, seconds and hertz. The reply names the `job`. It comes when the simulation is over, but \
after 40 seconds at the latest, or after `wait_seconds`. While `state` is `waiting` or `running`, call again with only \
`job` to wait on, or with `stop` to give it up. After 10 minutes it is given up anyway.

Each measurement comes back with its `value`, or `no_value` says why there is none. `passed` tells whether it keeps to \
`at_least` and `at_most`. get_simulation shows the curves.

Resistors, capacitors and inductors are simulated with their `value`, such as 4k7, 100n or 10uH. Everything else is \
left out, and so are those without a value that can be read. A load can stand in for such a part.

Read `rests_on` before you trust a result. `left_out` lists what is missing in it, with the nets that it touches, and a \
measurement there names it in `without`. `held` lists nets that nothing holds at a voltage, so theirs means nothing. \
`zero` is the net that counted as 0 V.

Example, 5 V switched on at VIN, and OUT has to be above 3 V after 1 ms:
simulate_circuit {circuit: \"<uuid>\", test_setup: {sources: [{name: \"supply\", plus: {net: \"VIN\"}, gives: {voltage: \
{type: \"constant\", value: 5}}}], calculation: {type: \"over_time\", duration: 0.005, start: \"from_zero\"}, \
measurements: [{name: \"after 1 ms\", of: {voltage: {plus: {net: \"OUT\"}}}, value: {type: \"at_time\", time: 0.001}, \
at_least: 3}]}}";

const GET_SIMULATION: &str = "\
Shows the curves of a finished simulation by the `job` that simulate_circuit named: the voltages of nets, and the \
currents into those pins that its test setup lists in `currents`.

A curve is a list of points, each with its time in seconds or its frequency in hertz, and its value. It has at most 200, \
but every highest and lowest point is among them. For more detail ask for a part with `from` and `to`. Over frequency \
each net has two curves, in dB and as an angle in degrees, both compared with the input. At rest there is only one \
`value`. `held` marks a net that nothing holds at a voltage, so its curve means nothing.

What does not fit into the reply is named in `not_shown`. Ask for fewer nets, or for fewer `points`.

Example: get_simulation {job: \"<uuid>\", nets: [\"OUT\"], from: 0.001, to: 0.002}";

/// So that all of them fit into a reply (A325).
const MOST_MEASUREMENTS: usize = 100;
/// For each curve (A325).
const MOST_POINTS: usize = 200;
/// Two ends, and a highest and lowest point between them.
const FEWEST_POINTS: usize = 4;

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct SimulateCircuit {
    /// Starts a simulation of this circuit.
    circuit: Option<CircuitId>,
    /// Only to start a simulation.
    test_setup: Option<TestSetup>,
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
    job: JobId,
    /// Everything that was recorded is shown when both `nets` and `currents` are left out.
    #[serde(default)]
    nets: Vec<NetName>,
    /// Pins such as `R1.1`.
    #[serde(default)]
    currents: Vec<String>,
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
    let SimulateCircuit { circuit, test_setup, job, stop, wait_seconds } = arguments;
    let simulations = tools.simulations();
    let longest = waiting::longest(wait_seconds)?;
    let job = match (circuit, test_setup, job) {
        (Some(circuit), Some(setup), None) if !stop => {
            if setup.measurements.len() > MOST_MEASUREMENTS {
                return Err(errors::invalid(format!("test_setup.measurements: at most {MOST_MEASUREMENTS} at once")));
            }
            simulations.start(SimulationRequest { actor: Actor::Agent, circuit, setup })?.job
        }
        (None, None, Some(job)) => job,
        _ => {
            let message = "give `circuit` and `test_setup` to start a simulation, or only `job` to wait for it or to \
                           stop it";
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
    value["rests_on"]["left_out"] = pages::first_if_any(&report.rests_on.left_out)?;
    value["rests_on"]["held"] = pages::first_if_any(&report.rests_on.held)?;
    Ok(ToolOutput::Json { value })
}

fn get_simulation(tools: &AgentTools, arguments: GetSimulation) -> Outcome<ToolOutput> {
    let GetSimulation { job, nets, currents, from, to, points } = arguments;
    let points = points.unwrap_or(MOST_POINTS);
    if !(FEWEST_POINTS..=MOST_POINTS).contains(&points) {
        return Err(errors::invalid(format!("points: from {FEWEST_POINTS} to {MOST_POINTS}")));
    }
    let of = nets.into_iter().map(Recorded::Net).chain(currents.into_iter().map(Recorded::Current)).collect();
    let is_part = from.is_some() || to.is_some();
    let part = is_part.then(|| [from.map_or(0.0, Quantity::get), to.map_or(f64::MAX, Quantity::get)]);
    let ShownCurves { axis, curves } = tools.simulations().curves(job, &CurvesRequest { of, part, points })?;

    let names: Vec<Value> = curves.iter().map(name).collect::<Outcome<_>>()?;
    let mut value = json!({ "job": job, "axis": axis });
    let curves = curves.into_iter().map(|curve| to_json(&rounded(curve))).collect::<Outcome<_>>()?;
    let shown = pages::add_fitting(&mut value, "curves", curves);
    value["not_shown"] = pages::first_if_any(&names[shown..])?;
    Ok(ToolOutput::Json { value })
}

fn name(curve: &Curve) -> Outcome {
    let mut name = to_json(&curve.of)?;
    name["unit"] = to_json(&curve.unit)?;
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
