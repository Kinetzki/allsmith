//! The colour of a part and what it is made of.

use allsmith_doc_model::{Color, Command, Material, Part, PartId};
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};

use crate::{
    changes, errors,
    tool::{Outcome, Tool},
    workspace::Workspace,
};

const SET_LOOK: &str = "\
Gives a part a color and says what it is made of. Pictures and STEP files show the color, and a part without one is \
grey. The material gives the part a weight, which measure tells. It changes no color. What you leave out stays as it \
is, and null takes it away. get_model shows both.

`material` is one of these names, or {name, density} for another one, with the density in kg/m³:
- metals: Steel, Stainless steel, Cast iron, Aluminum 6061, Aluminum 7075, Magnesium AZ91, Titanium grade 5, Brass, \
Bronze, Copper
- printed: PLA, PETG, ABS, ASA, TPU 95A, Nylon PA12, Polycarbonate, Print resin
- others: Acetal (POM), Acrylic, Silicone rubber, Carbon fiber plate, FR-4, Birch plywood

Ask the user what a part is made of if nobody has said it, because a wrong material gives a wrong weight.

Examples:
set_look {base_revision, part: \"<uuid>\", color: \"#c0392b\", material: \"PETG\"}
set_look {base_revision, part: \"<uuid>\", material: {name: \"Oak\", density: 720}}";

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct SetLook {
    /// The `revision` of the last result you read.
    base_revision: u64,
    part: PartId,
    /// sRGB, such as #1e90ff.
    #[serde(default, deserialize_with = "or_null")]
    color: Option<Option<Color>>,
    #[serde(default, deserialize_with = "or_null")]
    material: Option<Option<MadeOf>>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
#[serde(expecting = "expected the name of a material, or {name, density}")]
enum MadeOf {
    Listed(String),
    Own(Material),
}

/// Tells a field that is null from one that is left out, which stays `None`.
fn or_null<'de, D: Deserializer<'de>, T: Deserialize<'de>>(deserializer: D) -> Result<Option<Option<T>>, D::Error> {
    Option::deserialize(deserializer).map(Some)
}

pub fn tools() -> Vec<Tool> {
    vec![Tool::design("set_look", SET_LOOK, set_look)]
}

fn set_look(workspace: &mut dyn Workspace, arguments: SetLook) -> Outcome {
    let SetLook { base_revision, part, color, material } = arguments;
    if color.is_none() && material.is_none() {
        return Err(errors::invalid("say what to change: `color` or `material`"));
    }
    let material = material.map(|chosen| chosen.map(material_of).transpose()).transpose()?;
    let snapshot = workspace.view().snapshot();
    let now = snapshot.project.part(part);
    let command = Command::SetPartLook {
        part,
        color: color.unwrap_or_else(|| now?.color),
        material: material.unwrap_or_else(|| now?.material.clone()),
    };
    changes::apply(workspace, base_revision, vec![command], |_| Vec::new())
}

fn material_of(chosen: MadeOf) -> Outcome<Material> {
    match chosen {
        MadeOf::Own(material) => Ok(material),
        MadeOf::Listed(name) => Material::listed(&name).ok_or_else(|| {
            errors::invalid(format!(
                "material: {name:?} is not in the list of set_look, send {{name, density}} instead"
            ))
        }),
    }
}

/// Only what somebody has chosen.
pub fn with_look(part: &Part, mut shown: Value) -> Value {
    if let Some(color) = part.color {
        shown["color"] = json!(color);
    }
    if let Some(material) = &part.material {
        shown["material"] = json!(material);
    }
    shown
}
