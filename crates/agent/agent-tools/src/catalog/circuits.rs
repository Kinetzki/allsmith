//! Making, changing and reading schematics.

mod reading;

use std::{collections::BTreeSet, sync::Arc};

use allsmith_doc_model::{CircuitId, Command, ComponentId, PageId, TestSetupId};
use allsmith_electronics_model::{Circuit, Page};
use allsmith_session::{CheckedItem, CircuitStep};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    changes,
    checks::Earlier,
    pages,
    tool::{Outcome, Tool},
    workspace::Workspace,
};
use reading::Sheet;
pub use reading::{show_absence, shown_name};

const ADD_CIRCUIT: &str = "\
Adds an empty schematic with one page and returns its id as `circuit`. Fill it with edit_circuit, then make its board \
with add_board.

Example: add_circuit {base_revision, name: \"Blinker\"}";

const EDIT_CIRCUIT: &str = "\
Changes a schematic by a list of `edits`, applied in order as one change or not at all.

- `add_components` takes parts from the library, named as search_library shows them. What you leave out finds itself: \
the reference gets the next free number, value and footprint come from the symbol, and there is a free place on a \
page. The reply lists the new `components`, and as `left_out` the simulation models of the library that cannot be used.
- `connect` puts pins on a net by writing its name at each of them. No wires are needed, equal names are connected on \
all pages. A pin is written as reference and number or name, such as R1.2 or U1.PB0. If several pins share the name, \
as GND often does, use the numbers. `disconnect` takes the names away, `leave_open` marks pins that stay open on \
purpose, `rename_net` changes a name everywhere.
- `change_component` sets reference, value, footprint, `fitted`, `on_board`, `in_bill`, `in_placement` and fields such \
as the manufacturer. `delete_components` takes them off the board, too.
- `place` puts one component elsewhere, `move` shifts, turns or mirrors several `items`. Wires follow, all pins keep \
their nets. `place_text` moves or hides the reference or value of a component.
- `add_page`, `change_page`, `delete_page`.
- For people who read the pages: `add_wires`, `add_labels`, `add_supplies` with symbols such as power:GND, and \
`add_texts`. `delete` takes away what get_circuit lists as `item`.
- `set_test_setup` saves with the circuit what simulate_circuit takes, `delete_test_setup` deletes it. \
`set_simulation` takes a simulation model away. A new `value` alone keeps it.

Two resistors in series:
edits: [{type: \"add_components\", components: [{symbol: \"Device:R\", reference: \"R1\", value: \"10k\", footprint: \
\"Resistor_SMD:R_0603_1608Metric\"}, {symbol: \"Device:R\", reference: \"R2\", value: \"10k\", footprint: \
\"Resistor_SMD:R_0603_1608Metric\"}]}, {type: \"connect\", net: \"MID\", pins: [\"R1.2\", \"R2.1\"]}]";

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct AddCircuit {
    /// The `revision` of the last result you read.
    base_revision: u64,
    name: String,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct EditCircuit {
    /// The `revision` of the last result you read.
    base_revision: u64,
    circuit: CircuitId,
    edits: Vec<CircuitStep>,
}

pub fn tools() -> Vec<Tool> {
    vec![
        Tool::design("add_circuit", ADD_CIRCUIT, add_circuit).additive(),
        Tool::design("edit_circuit", EDIT_CIRCUIT, edit_circuit),
        Tool::reading("get_circuit", reading::GET_CIRCUIT, reading::get_circuit),
    ]
}

fn add_circuit(workspace: &mut dyn Workspace, arguments: AddCircuit) -> Outcome {
    let (id, page) = (CircuitId::new(), PageId::new());
    let pages = vec![Arc::new(Page::new(page, "Page 1"))];
    let circuit = Arc::new(Circuit::new(id, arguments.name, pages));
    changes::apply(workspace, arguments.base_revision, vec![Command::AddCircuit { circuit }], |_| {
        vec![("circuit", json!(id)), ("page", json!(page))]
    })
}

fn edit_circuit(workspace: &mut dyn Workspace, arguments: EditCircuit) -> Outcome {
    let EditCircuit { base_revision, circuit, edits } = arguments;
    let before = workspace.view();
    let components = &before.circuit(circuit)?.circuit.components;
    let known: BTreeSet<ComponentId> = components.iter().map(|component| component.id).collect();
    let setups: BTreeSet<TestSetupId> =
        before.circuit(circuit)?.circuit.test_setups.iter().map(|setup| setup.id).collect();
    let earlier = Earlier::around(&before, CheckedItem::Circuit(circuit))?;
    let outcome = workspace.draft(base_revision, circuit, edits)?;
    let after = workspace.view();
    let (snapshot, state) = (after.snapshot(), after.circuit(circuit)?);
    let sheet = Sheet { project: &snapshot.project, state: &state };
    let mut reply = changes::describe(&snapshot, &outcome, Vec::new())?;
    earlier.compare(&after, &outcome, &mut reply)?;
    let new = state.circuit.components.iter().filter(|component| !known.contains(&component.id));
    let new: Vec<Value> = new.map(|component| sheet.component(component)).collect();
    let new_setups = state.circuit.test_setups.iter().filter(|setup| !setups.contains(&setup.id));
    let new_setups: Vec<_> = new_setups.map(|setup| json!({ "id": setup.id, "name": setup.name })).collect();
    if !new_setups.is_empty() {
        reply["test_setups"] = json!(new_setups);
    }
    if !new.is_empty() {
        pages::add(&mut reply, "components", new, 0);
    }
    Ok(reply)
}
