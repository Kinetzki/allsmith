//! The simulator.

use allsmith_electronics_model::TestSetup;
use allsmith_ids::{CircuitId, JobId};
use allsmith_session::Actor;
use allsmith_simulation_jobs::{JobState, SimulationReport, SimulationRequest};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    AgentTools, CancelFlag, ToolOutput,
    changes::to_json,
    errors, pages,
    tool::{Outcome, Tool},
    waiting,
};

const SIMULATE_CIRCUIT: &str = "\
Calculates the voltages in a schematic, as SPICE does. It changes nothing in the project.

To start, give `circuit` and `test_setup`: what supplies the circuit, what to calculate and what to measure. Names of \
nets are those of get_circuit. All quantities are plain numbers in volts, seconds and hertz. The reply names the `job`. \
It comes when the simulation is over, but after 40 seconds at the latest, or after `wait_seconds`. While `state` is \
`running`, call again with only `job` to wait on, or with `stop` to give it up. After 10 minutes it is given up anyway.

Resistors, capacitors and inductors are simulated with their `value`, such as 4k7, 100n or 10uH. Everything else is \
left out, and so are those without a value that can be read.

Read `rests_on` before you trust a result. `left_out` lists what is missing in it, with the nets that it touches. \
`held` lists nets that nothing holds at a voltage, so theirs means nothing. `zero` is the net that counted as 0 V.

Example, 5 V switched on at VIN and OUT measured 1 ms later:
simulate_circuit {circuit: \"<uuid>\", test_setup: {sources: [{name: \"supply\", plus: {net: \"VIN\"}, gives: {type: \
\"constant_voltage\", volts: 5}}], calculation: {type: \"over_time\", duration: 0.005, start: \"from_zero\"}, \
measurements: [{name: \"after 1 ms\", plus: {net: \"OUT\"}, value: {type: \"at_time\", time: 0.001}}]}}";

/// So that all of them fit into a reply (A325).
const MOST_MEASUREMENTS: usize = 100;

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

pub fn tools() -> Vec<Tool> {
    vec![Tool::cancellable("simulate_circuit", SIMULATE_CIRCUIT, simulate_circuit).read_only()]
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
