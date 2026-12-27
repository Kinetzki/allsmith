//! Opens a whole project of KiCad: its settings, its schematic with all sheets, and its board.

mod difference;
mod join;
mod load;
mod own_library;

pub use difference::{Difference, Property};
pub use join::PadNets;

use std::collections::BTreeMap;

use allsmith_electronics_model::{Board, Circuit, ComponentId, Footprint, LibraryRef, SimulationModel, Symbol};
use thiserror::Error;

use crate::{
    KicadError, ModelFiles, Reading, board,
    project::load::{Loader, Read},
    schematic, settings, simulation,
};

/// The documents of a project, which refer to each other. The copper on the board still has KiCad's names for the
/// nets, and so have `pads`.
#[derive(Debug, Clone, PartialEq)]
pub struct KicadProject {
    pub circuit: Option<Circuit>,
    /// Without a circuit, all its footprints belong to it alone (A152).
    pub board: Option<Board>,
    pub symbols: Vec<Symbol>,
    pub footprints: Vec<Footprint>,
    /// Those that components have, and those that could not be given to one.
    pub models: Vec<SimulationModel>,
    pub pads: PadNets,
    /// The footprints that components name and that are not on the board.
    pub wanted: BTreeMap<ComponentId, LibraryRef>,
    pub differences: Vec<Difference>,
}

/// `E` is the trouble of whatever provides the files.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum ProjectError<E> {
    #[error(transparent)]
    Kicad(#[from] KicadError),
    #[error("{0}")]
    Files(E),
    #[error("there is neither a {0}.kicad_sch nor a {0}.kicad_pcb")]
    Empty(String),
}

/// `name` is that of the project's files without their ending. `read` gets paths that start at the folder of the
/// project, as KiCad writes them, and answers `None` for a file that does not exist or must not be read.
pub fn read_project<E>(
    name: &str,
    read: Read<'_, E>,
    models: ModelFiles<'_>,
) -> Result<Reading<KicadProject>, ProjectError<E>> {
    let mut loader = Loader::new(read);
    let settings = loader.file(&format!("{name}.kicad_pro"), settings::read)?.unwrap_or_default();
    loader.file(&format!("{name}.kicad_dru"), settings::own_rules)?;
    let (tops, files) = loader.top_sheets(name, &settings.sheets)?;
    let schematic = if files.is_empty() {
        None
    } else {
        let mut workbook = None;
        if let Some((path, missing)) = &settings.workbook {
            let path = schematic::beside("", path);
            workbook = loader.extra(&path, "the tabs of the simulator", simulation::read_workbook)?;
            if workbook.is_none() && !loader.left_out.iter().any(|left_out| left_out.file == path) {
                loader.left_out.push(missing.clone());
            }
        }
        Some(loader.keep(schematic::assemble(name, &tops, &files, &settings, workbook.as_ref(), models)?))
    };
    let board = loader.file(&format!("{name}.kicad_pcb"), |source| board::read(source, &settings))?;
    if schematic.is_none() && board.is_none() {
        return Err(ProjectError::Empty(name.to_owned()));
    }
    if board.is_none() {
        loader.left_out.extend(settings.named_classes);
    }
    let mut project = join::join(schematic, board);
    loader.look_into_own_library(name, &mut project)?;
    Ok(Reading { item: project, left_out: loader.left_out })
}
