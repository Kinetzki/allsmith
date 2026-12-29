//! The Gerber job file, which says about the board what its pictures cannot (A542). It follows the specification in
//! revision 2020.08, which knows no usual values: what is not in the file has to be asked for.

use allsmith_electronics_model::{Board, Bounds, CopperLayer, Length};
use allsmith_electronics_state::BoardState;
use serde_json::{Value, json};

use crate::{
    FabricationError,
    package::{File, Shows, outline, packed_name},
};

/// Without this note, the specification means the copper before anything is plated onto it.
const FINISHED: &str = "Finished thickness, plating included";

/// `files` are those that it describes.
pub fn file(state: &BoardState, files: &[File]) -> Result<File, FabricationError> {
    let board = &*state.board;
    let (edge, _) = outline(state)?;
    let size = Bounds::of(edge.iter().copied()).map_or([0; 2], |bounds| [bounds.width(), bounds.height()]);
    let [width, height] = size.map(Length::from_nm);
    let job = json!({
        "Header": {
            "GenerationSoftware": {
                "Vendor": "allsmith",
                "Application": "allsmith",
                "Version": env!("CARGO_PKG_VERSION"),
            },
        },
        "GeneralSpecs": {
            "Size": { "X": width, "Y": height },
            "LayerNumber": board.copper_layers,
            "BoardThickness": board.thickness,
        },
        "MaterialStackup": stackup(board),
        "FilesAttributes": files.iter().filter_map(|file| attributes(board, file)).collect::<Vec<_>>(),
    });
    Ok(File { name: "job.gbrjob".to_owned(), content: format!("{job:#}\n"), shows: None })
}

/// From front to back. All layers have to be there, but only those of the bare board, so solder paste is none of them.
fn stackup(board: &Board) -> Vec<Value> {
    let [legend, mask, insulation] = ["Legend", "SolderMask", "Dielectric"].map(|kind| json!({ "Type": kind }));
    let copper = CopperLayer::stack(board.copper_layers).map(|layer| {
        json!({
            "Type": "Copper",
            "Name": layer.to_string(),
            "Thickness": board.copper_thickness.on(layer),
            "Note": FINISHED,
        })
    });
    let inside = copper.flat_map(|copper| [insulation.clone(), copper]).skip(1);
    [legend.clone(), mask.clone()].into_iter().chain(inside).chain([mask, legend]).collect()
}

/// Nothing for a list.
fn attributes(board: &Board, file: &File) -> Option<Value> {
    let Shows { function, polarity, format } = file.shows.as_ref()?;
    let mut attributes = json!({
        "Path": packed_name(board, &file.name),
        "FileFunction": function,
        "FileFormat": format,
    });
    if let Some(polarity) = polarity {
        attributes["FilePolarity"] = json!(polarity);
    }
    Some(attributes)
}
