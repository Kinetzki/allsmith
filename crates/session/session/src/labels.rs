//! What a change is called in the undo history and the log. Labels never contain names from the
//! model, because the log must not either.

use allsmith_board_tools::BoardTool;
use allsmith_doc_model::Command;
use allsmith_sketch_tools::SketchTool;

pub(crate) const ADD_CASE: &str = "Add case";
pub(crate) const ADD_SIMULATION_MODEL: &str = "Add simulation model";
pub(crate) const ADD_STANDARD_PART: &str = "Add standard part";
pub(crate) const ARRANGE: &str = "Suggest placement";
pub(crate) const EDIT_CIRCUIT: &str = "Edit circuit";
pub(crate) const EXCHANGE_PART: &str = "Exchange part";
pub(crate) const INSERT_DXF: &str = "Insert DXF file";
pub(crate) const MOVE_ON_BOARD: &str = "Move on board";
pub(crate) const REPEAT_INSTANCE: &str = "Repeat instance";
pub(crate) const TAKE_EDGES: &str = "Take edges";

pub(crate) fn label(commands: &[Command]) -> String {
    match commands {
        [] => "Change".to_owned(),
        [only] => describe(only),
        [first, rest @ ..] => format!("{} and {} more", describe(first), rest.len()),
    }
}

pub(crate) fn board_tool(tool: &BoardTool) -> &'static str {
    match tool {
        BoardTool::Align { .. } => "Align components",
        BoardTool::Spread { .. } => "Spread components",
        BoardTool::Grid { .. } => "Set in grid",
        BoardTool::Circle { .. } => "Set on circle",
        BoardTool::Stitch { .. } => "Stitch with vias",
        BoardTool::LineWithVias { .. } => "Line tracks with vias",
        BoardTool::HeatVias { .. } => "Set vias under pad",
        BoardTool::CleanUp { .. } => "Clean up tracks",
        BoardTool::Widen { .. } => "Widen tracks",
        BoardTool::PlaceNames { .. } => "Place names",
        BoardTool::RepeatChannel { .. } => "Repeat layout",
    }
}

pub(crate) fn sketch_tool(tool: &SketchTool) -> &'static str {
    match tool {
        SketchTool::Slot { .. } => "Draw slot",
        SketchTool::Polygon { .. } => "Draw polygon",
        SketchTool::RoundCorner { .. } => "Round corner",
        SketchTool::BevelCorner { .. } => "Bevel corner",
        SketchTool::Trim { .. } => "Trim curve",
        SketchTool::Offset { .. } => "Offset curves",
        SketchTool::Mirror { .. } => "Mirror in sketch",
    }
}

fn describe(command: &Command) -> String {
    let fixed = match command {
        Command::AddFeature { feature, .. } => return format!("Add {}", feature.kind.label().to_lowercase()),
        Command::EditFeature { kind, .. } => return format!("Edit {}", kind.label().to_lowercase()),
        Command::RenameProject { .. } => "Rename project",
        Command::SetUnits { .. } => "Set units",
        Command::EditNumbers { .. } => "Edit numbers",
        Command::AddPart { .. } => "Add part",
        Command::RenamePart { .. } => "Rename part",
        Command::DeletePart { .. } => "Delete part",
        Command::DuplicatePart { .. } => "Duplicate part",
        Command::SetPartLook { .. } => "Set color and material",
        Command::ChooseForExport { .. } => "Choose what to export",
        Command::RenameFeature { .. } => "Rename feature",
        Command::DeleteFeature { .. } => "Delete feature",
        Command::SwitchFeature { off: true, .. } => "Switch feature off",
        Command::SwitchFeature { off: false, .. } => "Switch feature on",
        Command::MoveFeature { .. } => "Move feature",
        Command::EditSketch { .. } => "Edit sketch",
        Command::AddAssembly { .. } => "Add assembly",
        Command::RenameAssembly { .. } => "Rename assembly",
        Command::DeleteAssembly { .. } => "Delete assembly",
        Command::AddInstance { .. } => "Add instance",
        Command::DeleteInstance { .. } => "Delete instance",
        Command::PlaceInstance { .. } => "Place instance",
        Command::ExchangePart { .. } => EXCHANGE_PART,
        Command::AddJoint { .. } => "Add joint",
        Command::EditJoint { .. } => "Edit joint",
        Command::DeleteJoint { .. } => "Delete joint",
        Command::AddDrawing { .. } => "Add drawing",
        Command::RenameDrawing { .. } => "Rename drawing",
        Command::DeleteDrawing { .. } => "Delete drawing",
        Command::SetSheet { .. } => "Set sheet",
        Command::SetTitleBlock { .. } => "Edit title block",
        Command::AddView { .. } => "Add view",
        Command::EditView { .. } => "Edit view",
        Command::DeleteView { .. } => "Delete view",
        Command::AddDimension { .. } => "Add dimension",
        Command::EditDimension { .. } => "Edit dimension",
        Command::DeleteDimension { .. } => "Delete dimension",
        Command::AddNote { .. } => "Add note",
        Command::EditNote { .. } => "Edit note",
        Command::DeleteNote { .. } => "Delete note",
        Command::SetPartsList { shown: true, .. } => "Show parts list",
        Command::SetPartsList { shown: false, .. } => "Hide parts list",
        Command::AddCircuit { .. } => "Add circuit",
        Command::RenameCircuit { .. } => "Rename circuit",
        Command::DeleteCircuit { .. } => "Delete circuit",
        Command::EditCircuit { .. } => EDIT_CIRCUIT,
        Command::AddBoard { .. } => "Add board",
        Command::RenameBoard { .. } => "Rename board",
        Command::DeleteBoard { .. } => "Delete board",
        Command::EditBoard { .. } => "Edit board",
        Command::AddSymbol { .. } => "Add symbol",
        Command::EditSymbol { .. } => "Edit symbol",
        Command::DeleteSymbol { .. } => "Delete symbol",
        Command::AddFootprint { .. } => "Add footprint",
        Command::EditFootprint { .. } => "Edit footprint",
        Command::DeleteFootprint { .. } => "Delete footprint",
        Command::AddSimulationModel { .. } => ADD_SIMULATION_MODEL,
        Command::RenameSimulationModel { .. } => "Rename simulation model",
        Command::DeleteSimulationModel { .. } => "Delete simulation model",
    };
    fixed.to_owned()
}
