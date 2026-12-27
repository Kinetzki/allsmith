//! Models that say how components behave in a simulation.

use allsmith_doc_model::{CircuitId, ComponentId};
use allsmith_electronics_model::{Circuit, same_reference};
use allsmith_session::{Actor, GivenModel, ModelRequest, ModelSource, StatedPins};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    AgentTools, ToolOutput, changes, errors, pages,
    tool::{Outcome, Tool},
};

const ADD_SIMULATION_MODEL: &str = "\
Gives components a simulation model. Everything but resistors, capacitors and inductors needs one, or simulate_circuit \
leaves it out.

`components` are references, and `and_alike` takes all others with the same symbol and value as well. `model` is one of:
- {type: \"data_sheet\", values: {kind: ...}}: made from a few values of the part's data sheet, for diodes, \
transistors, op-amps, regulators and others. Take the values from the data sheet or from the user, not from memory. \
Give the optional ones, too: `lacks` in the reply says what the model does without.
- {type: \"file\", path, entry, values}: a SPICE model of the manufacturer in the project folder. `entry` names one if \
the file has several, `values` are numbers that it needs.
- {type: \"text\", text, entry, values}: the same without a file.
- {type: \"project\", model}: one that get_circuit lists under `models`.

A component that gets another value keeps its model, and the check of the circuit warns with `model_of_old_value`. Give \
it the model of the new part, or the same one again if that fits, too.

Pins are matched by their names. When that leaves a doubt, PINS_UNMATCHED lists the pins of both, and as `notes` the \
comments of the file, which often say what each pin is. Then call again with `pins`: one object for each copy of the \
model in the part, with every pin of the model and the number of the component's pin, or null for one that stays open.

Models are checked line by line. MODEL_REFUSED names the statement that cannot be used. `left_out` lists statements of \
a file that only matter to a simulation of its own, `refused` its other models that cannot be used.

Example, a diode with 0.7 V at 1 A:
add_simulation_model {base_revision, circuit, components: [\"D1\"], model: {type: \"data_sheet\", values: {kind: \
\"diode\", forward_voltage: 0.7, forward_current: 1}}}";

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct AddSimulationModel {
    /// The `revision` of the last result you read.
    base_revision: u64,
    circuit: CircuitId,
    /// References such as `U3`.
    components: Vec<String>,
    /// Also to all other components that have the symbol and the value of one of them.
    #[serde(default)]
    and_alike: bool,
    model: ModelSource,
    /// Only needed when the names of the pins do not say it.
    pins: Option<Vec<StatedPins>>,
}

pub fn tools() -> Vec<Tool> {
    vec![Tool::app("add_simulation_model", ADD_SIMULATION_MODEL, add_simulation_model)]
}

fn add_simulation_model(tools: &AgentTools, arguments: AddSimulationModel) -> Outcome<ToolOutput> {
    let AddSimulationModel { base_revision, circuit, components, and_alike, model: source, pins } = arguments;
    let session = tools.session();
    let components = by_reference(&session.view().circuit(circuit)?.circuit, &components)?;
    let request = ModelRequest {
        actor: Actor::Agent,
        base_revision: Some(base_revision),
        circuit,
        components,
        and_alike,
        source,
        pins,
    };
    let GivenModel { outcome, model, components, left_out, refused } = session.give_simulation_model(request)?;
    let snapshot = session.snapshot();
    let given = snapshot.project.simulation_models.iter().find(|known| known.id == model);
    let known = snapshot.project.circuit(circuit);
    let reference = |id: &ComponentId| Some(&known?.component(*id)?.reference);
    let mut more = vec![
        ("model", json!(model)),
        ("name", json!(given.map(|given| &given.name))),
        ("components", json!(components.iter().filter_map(reference).collect::<Vec<_>>())),
        ("left_out", pages::first_if_any(&left_out)?),
        ("refused", pages::first_if_any(&refused)?),
    ];
    more.extend(given.and_then(|given| given.behavior.lacks()).map(|lacks| ("lacks", json!(lacks))));
    Ok(ToolOutput::Json { value: changes::describe(&snapshot, &outcome, more)? })
}

fn by_reference(circuit: &Circuit, references: &[String]) -> Outcome<Vec<ComponentId>> {
    let find = |reference: &String| {
        let found = circuit.components.iter().find(|component| same_reference(&component.reference, reference));
        let missing = || errors::error("NOT_FOUND", format!("the circuit has no component {reference}"));
        found.map(|component| component.id).ok_or_else(missing)
    };
    references.iter().map(find).collect()
}
