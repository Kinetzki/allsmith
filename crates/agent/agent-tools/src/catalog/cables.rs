//! What a cable between two plugs would connect.

use allsmith_session::{PlugName, ProjectView};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    changes::to_json,
    tool::{Outcome, Tool},
};

const CHECK_CABLE: &str = "\
Compares two plugs pin by pin, as a cable between them would connect their nets. Nothing changes. The two can belong \
to different schematics. No check of one board alone finds a cable that connects the wrong things, so use this before \
boards that belong together are made.

`one` and `other` are components, such as J1 of a schematic. Pins of the same number meet. With `reversed` the first \
pin meets the last one, among pins with the same letters. A plug compared with itself in reverse tells what happens \
when it is put in the wrong way around.

`wires` lists what each wire connects, first what does not fit. `fit` is one of:
- supply_on_ground: a short circuit as soon as there is power.
- different: two nets with different names. Often only the names differ, so look at what both lead to.
- unnamed: nobody has named one of the nets, so its name says nothing.
- one_side: only one side is connected.
- same: nets of the same name, or ground on both sides.
- open: neither side is connected.

Names are compared without the page in front of them. Pins called MP only hold the plug and are left out. `no_plugs` \
names components that do not look like a plug.

Example: check_cable {one: {circuit: \"<uuid>\", component: \"J1\"}, other: {circuit: \"<uuid>\", component: \"J2\"}, \
reversed: true}";

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct CheckCable {
    one: PlugName,
    other: PlugName,
    #[serde(default)]
    reversed: bool,
}

pub fn tools() -> Vec<Tool> {
    vec![Tool::reading("check_cable", CHECK_CABLE, check_cable)]
}

fn check_cable(view: &ProjectView<'_>, CheckCable { one, other, reversed }: CheckCable) -> Outcome {
    let mut reply = to_json(&view.cable(&one, &other, reversed)?)?;
    reply["revision"] = json!(view.revision());
    Ok(reply)
}
