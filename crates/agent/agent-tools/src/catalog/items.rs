//! Creating, renaming and deleting whole documents, and the project's settings.

use allsmith_doc_model::{AssemblyId, Command, DisplayUnits, DrawingId, FeatureId, PartId, Sheet};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::model::ItemRef;
use crate::{
    changes,
    tool::{Outcome, Tool},
    workspace::Workspace,
};

const ADD_PART: &str = "\
Adds an empty part and returns its id as `part`. Continue with add_sketch and add_feature.

Example: add_part {base_revision, name: \"Bracket\"}";

const ADD_ASSEMBLY: &str = "\
Adds an empty assembly and returns its id as `assembly`. Place parts in it with edit_assembly.";

const ADD_DRAWING: &str = "\
Adds an empty drawing sheet and returns its id as `drawing`. The default sheet is A3 landscape (420 x 297 mm) at scale \
1 with first-angle projection. Add views and dimensions with edit_drawing.";

const RENAME_ITEM: &str = "\
Renames the project, a part, an assembly, a drawing, or one feature of a part.

Example: rename_item {base_revision, item: {type: \"part\", id: \"<uuid>\"}, name: \"Lid\"}";

const DELETE_ITEM: &str = "\
Deletes a whole part, assembly or drawing. Whatever used it stays: instances of a deleted part are listed under \
`problems`, and get_drawing shows views that lost their model. undo brings everything back. Use delete_feature for a \
single feature.";

const SET_UNITS: &str = "\
Sets the units people see in the app and in drawings. Tools always take and return millimetres, whatever is set here.";

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct AddNamed {
    /// The `revision` of the last result you read.
    base_revision: u64,
    name: String,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct AddDrawing {
    /// The `revision` of the last result you read.
    base_revision: u64,
    name: String,
    #[serde(default)]
    sheet: Sheet,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum Named {
    Project,
    Part { id: PartId },
    Assembly { id: AssemblyId },
    Drawing { id: DrawingId },
    Feature { part: PartId, id: FeatureId },
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct RenameItem {
    /// The `revision` of the last result you read.
    base_revision: u64,
    item: Named,
    name: String,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct DeleteItem {
    /// The `revision` of the last result you read.
    base_revision: u64,
    item: ItemRef,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct SetUnits {
    /// The `revision` of the last result you read.
    base_revision: u64,
    units: DisplayUnits,
}

pub fn tools() -> Vec<Tool> {
    vec![
        Tool::design("add_part", ADD_PART, add_part).additive(),
        Tool::design("add_assembly", ADD_ASSEMBLY, add_assembly).additive(),
        Tool::design("add_drawing", ADD_DRAWING, add_drawing).additive(),
        Tool::design("rename_item", RENAME_ITEM, rename_item),
        Tool::design("delete_item", DELETE_ITEM, delete_item),
        Tool::design("set_units", SET_UNITS, set_units),
    ]
}

fn add_part(workspace: &mut dyn Workspace, arguments: AddNamed) -> Outcome {
    let id = PartId::new();
    let command = Command::AddPart { id, name: arguments.name };
    changes::apply(workspace, arguments.base_revision, vec![command], |_| vec![("part", json!(id))])
}

fn add_assembly(workspace: &mut dyn Workspace, arguments: AddNamed) -> Outcome {
    let id = AssemblyId::new();
    let command = Command::AddAssembly { id, name: arguments.name };
    changes::apply(workspace, arguments.base_revision, vec![command], |_| vec![("assembly", json!(id))])
}

fn add_drawing(workspace: &mut dyn Workspace, arguments: AddDrawing) -> Outcome {
    let id = DrawingId::new();
    let command = Command::AddDrawing { id, name: arguments.name, sheet: arguments.sheet };
    changes::apply(workspace, arguments.base_revision, vec![command], |_| vec![("drawing", json!(id))])
}

fn rename_item(workspace: &mut dyn Workspace, arguments: RenameItem) -> Outcome {
    let name = arguments.name;
    let command = match arguments.item {
        Named::Project => Command::RenameProject { name },
        Named::Part { id } => Command::RenamePart { part: id, name },
        Named::Assembly { id } => Command::RenameAssembly { assembly: id, name },
        Named::Drawing { id } => Command::RenameDrawing { drawing: id, name },
        Named::Feature { part, id } => Command::RenameFeature { part, feature: id, name },
    };
    changes::apply(workspace, arguments.base_revision, vec![command], |_| Vec::new())
}

fn delete_item(workspace: &mut dyn Workspace, arguments: DeleteItem) -> Outcome {
    let command = match arguments.item {
        ItemRef::Part(part) => Command::DeletePart { part },
        ItemRef::Assembly(assembly) => Command::DeleteAssembly { assembly },
        ItemRef::Drawing(drawing) => Command::DeleteDrawing { drawing },
    };
    changes::apply(workspace, arguments.base_revision, vec![command], |_| Vec::new())
}

fn set_units(workspace: &mut dyn Workspace, arguments: SetUnits) -> Outcome {
    let command = Command::SetUnits { units: arguments.units };
    changes::apply(workspace, arguments.base_revision, vec![command], |_| Vec::new())
}
