//! What a change is called in the undo history and the log. Labels never contain names from the
//! model, because the log must not either.

use allsmith_doc_model::Command;

pub(crate) const ADD_SIMULATION_MODEL: &str = "Add simulation model";
pub(crate) const ARRANGE: &str = "Suggest placement";
pub(crate) const EDIT_CIRCUIT: &str = "Edit circuit";
pub(crate) const MOVE_ON_BOARD: &str = "Move on board";

pub(crate) fn label(commands: &[Command]) -> String {
    match commands {
        [] => "Change".to_owned(),
        [only] => describe(only),
        [first, rest @ ..] => format!("{} and {} more", describe(first), rest.len()),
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
        Command::ChooseForExport { .. } => "Choose what to export",
        Command::RenameFeature { .. } => "Rename feature",
        Command::DeleteFeature { .. } => "Delete feature",
        Command::EditSketch { .. } => "Edit sketch",
        Command::AddAssembly { .. } => "Add assembly",
        Command::RenameAssembly { .. } => "Rename assembly",
        Command::DeleteAssembly { .. } => "Delete assembly",
        Command::AddInstance { .. } => "Add instance",
        Command::DeleteInstance { .. } => "Delete instance",
        Command::PlaceInstance { .. } => "Place instance",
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
