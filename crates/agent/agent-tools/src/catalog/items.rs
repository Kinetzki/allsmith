//! Creating, renaming and deleting whole documents, and the project's settings.

use allsmith_doc_model::{
    AssemblyId, BoardId, CircuitId, Command, DisplayUnits, DrawingId, ExportItem, FeatureId, PartId, Sheet,
    SimulationModelId,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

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
Renames the project, a part, an assembly, a drawing, a circuit, a board, a simulation model, or one feature of a part.

Example: rename_item {base_revision, item: {type: \"part\", id: \"<uuid>\"}, name: \"Lid\"}";

const DELETE_ITEM: &str = "\
Deletes a whole part, assembly, drawing, circuit or board. Whatever used it stays: instances of a deleted part are \
listed under `problems`, and get_drawing shows views that lost their model. A circuit takes its board along. A \
simulation model can only go when no component has it. undo brings everything back. Use delete_feature for a single \
feature.";

const SET_UNITS: &str = "\
Sets the units people see in the app and in drawings. Tools always take and return millimetres, whatever is set here.";

const CHOOSE_FOR_EXPORT: &str = "\
Says which parts and boards get files when the user exports several at once: parts as STL files, such as for a 3D \
printer, and boards for JLCPCB or as factory files. All of them do until somebody leaves some out. Those that you do \
not name keep their choice, and get_model shows `left_out_of_export` at those that are left out. This writes no files: \
export_file does, for one part or board at a time and whatever is chosen here.

Example: choose_for_export {base_revision, items: [{type: \"part\", id: \"<uuid>\"}], chosen: false}";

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
    Circuit { id: CircuitId },
    Board { id: BoardId },
    SimulationModel { id: SimulationModelId },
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
#[serde(tag = "type", content = "id", rename_all = "snake_case")]
enum Deletable {
    Part(PartId),
    Assembly(AssemblyId),
    Drawing(DrawingId),
    Circuit(CircuitId),
    Board(BoardId),
    SimulationModel(SimulationModelId),
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct DeleteItem {
    /// The `revision` of the last result you read.
    base_revision: u64,
    item: Deletable,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct SetUnits {
    /// The `revision` of the last result you read.
    base_revision: u64,
    units: DisplayUnits,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ChooseForExport {
    /// The `revision` of the last result you read.
    base_revision: u64,
    /// At least one.
    items: Vec<ExportItem>,
    /// false leaves them out.
    chosen: bool,
}

pub fn tools() -> Vec<Tool> {
    vec![
        Tool::design("add_part", ADD_PART, add_part).additive(),
        Tool::design("add_assembly", ADD_ASSEMBLY, add_assembly).additive(),
        Tool::design("add_drawing", ADD_DRAWING, add_drawing).additive(),
        Tool::design("rename_item", RENAME_ITEM, rename_item),
        Tool::design("delete_item", DELETE_ITEM, delete_item),
        Tool::design("set_units", SET_UNITS, set_units),
        Tool::design("choose_for_export", CHOOSE_FOR_EXPORT, choose_for_export),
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
        Named::Circuit { id } => Command::RenameCircuit { circuit: id, name },
        Named::Board { id } => Command::RenameBoard { board: id, name },
        Named::SimulationModel { id } => Command::RenameSimulationModel { simulation_model: id, name },
        Named::Feature { part, id } => Command::RenameFeature { part, feature: id, name },
    };
    changes::apply(workspace, arguments.base_revision, vec![command], |_| Vec::new())
}

fn delete_item(workspace: &mut dyn Workspace, arguments: DeleteItem) -> Outcome {
    let command = match arguments.item {
        Deletable::Part(part) => Command::DeletePart { part },
        Deletable::Assembly(assembly) => Command::DeleteAssembly { assembly },
        Deletable::Drawing(drawing) => Command::DeleteDrawing { drawing },
        Deletable::Circuit(circuit) => Command::DeleteCircuit { circuit },
        Deletable::Board(board) => Command::DeleteBoard { board },
        Deletable::SimulationModel(simulation_model) => Command::DeleteSimulationModel { simulation_model },
    };
    changes::apply(workspace, arguments.base_revision, vec![command], |_| Vec::new())
}

fn set_units(workspace: &mut dyn Workspace, arguments: SetUnits) -> Outcome {
    let command = Command::SetUnits { units: arguments.units };
    changes::apply(workspace, arguments.base_revision, vec![command], |_| Vec::new())
}

fn choose_for_export(workspace: &mut dyn Workspace, arguments: ChooseForExport) -> Outcome {
    let ChooseForExport { base_revision, items, chosen } = arguments;
    changes::apply(workspace, base_revision, vec![Command::ChooseForExport { items, chosen }], |_| Vec::new())
}
