//! How two things lie to each other.

use allsmith_doc_model::ModelRef;
use allsmith_session::{MeasuredThing, ProjectView};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{assemblies::boxed, topology};
use crate::{
    changes::to_json,
    tool::{Outcome, Tool},
};

const MEASURE: &str = "\
Tells how two things lie to each other, in millimetres and degrees. Nothing changes. Use it to check a distance \
instead of working it out from positions.

In a part, `a` and `b` are faces or edges, each given as its `shape`: a reference from get_topology. In an assembly each \
names an `instance`, which is measured where the joints put it: as a whole, or only a `shape` of its part or board, or a \
`component` on its board, such as U3. A board as a whole is its plate without the components.

`distance` is the smallest one, and `points` tells where it is, first on `a`, then on `b`. It is 0 when they touch. \
`shares_space` is true when two whole things collide; check_interference tells how much. `angle` goes from 0 \
(parallel, also an axis along a face) to 90. `between` holds the distances of planes, axes, lines and centres, which \
is often what a drawing means: two holes are as far apart as their axes, not as their walls. It is empty where there is \
none, such as between faces that are not parallel. `boxes` names components with a 3D shape that cannot be used, so that \
a simple body was measured in its place.

To find everything that is too close, call check_interference with a `gap`.

An edge of a part and one of its faces:
measure {model: {type: \"part\", id: \"<uuid>\"}, a: {shape: <reference of an edge>}, b: {shape: <reference of a face>}}
The room between a lid and a component under it:
measure {model: {type: \"assembly\", id: \"<uuid>\"}, a: {instance: \"<uuid>\"}, b: {instance: \"<uuid>\", component: \
\"R1\"}}";

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Measure {
    model: ModelRef,
    a: MeasuredThing,
    b: MeasuredThing,
}

pub fn tools() -> Vec<Tool> {
    vec![Tool::reading("measure", MEASURE, measure)]
}

fn measure(view: &ProjectView<'_>, Measure { model, a, b }: Measure) -> Outcome {
    let measured = view.measure(model, &a, &b)?;
    let mut reply = to_json(&measured)?;
    topology::round(&mut reply, 4);
    reply["boxes"] = json!(boxed(&measured.boxes));
    reply["revision"] = json!(view.revision());
    Ok(reply)
}
