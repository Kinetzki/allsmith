//! Takes over projects of KiCad, and gives ours to it (D37).

use std::{collections::BTreeMap, io, path::Path, sync::Arc};

use allsmith_doc_model::{BoardId, CircuitId, Command, ComponentId, FootprintId, Project, name_from};
use allsmith_electronics_builder::adopt;
use allsmith_electronics_model::{Board, Circuit, ComponentSimulation, Footprint, LibraryRef, Shelf};
use allsmith_kicad_format::{
    Difference, KicadProject, LeftOut, ModelPlace, Reading, SavedProject, SavedShape, read_project, write_project,
};
use allsmith_part_library::{LibraryError, PartSource};
use allsmith_project_store::{ExportScope, FolderFiles, ProjectRepository, SourceFolder, StoreError};
use serde::Serialize;
use serde_json::json;
use ts_rs::TS;

use crate::{
    Actor, ChangeOutcome, ErrorCode, Session, SessionError,
    error_mapping::while_importing,
    exchange::{Contents, Data, scope},
    model::Model,
    session::logged,
};

/// The documents that came from KiCad, and what of them is missing or does not fit together.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct OpenedKicad {
    pub outcome: ChangeOutcome,
    pub circuit: Option<CircuitId>,
    pub board: Option<BoardId>,
    pub left_out: Vec<LeftOut>,
    pub differences: Vec<Difference>,
}

impl Session {
    /// Adds the schematic and the board of a KiCad project to this one (A152). `path` is any of its three files.
    pub fn open_kicad(
        &self,
        actor: Actor,
        base_revision: Option<u64>,
        path: &Path,
    ) -> Result<OpenedKicad, SessionError> {
        self.take_over(actor, base_revision, path, scope(actor))
    }

    /// For an agent, from a folder outside this project that the user has opened to agents (D62). Whoever calls this
    /// has checked that the path stays in there.
    pub fn open_kicad_from_outside(&self, base_revision: u64, path: &Path) -> Result<OpenedKicad, SessionError> {
        self.take_over(Actor::Agent, Some(base_revision), path, ExportScope::Anywhere)
    }

    fn take_over(
        &self,
        actor: Actor,
        base_revision: Option<u64>,
        path: &Path,
        scope: ExportScope,
    ) -> Result<OpenedKicad, SessionError> {
        logged(actor, "open KiCad", || {
            let name = kicad_project_name(path)?;
            let mut writer = self.begin(actor, base_revision)?;
            let folder = self.repository.open_folder_of(path, scope).map_err(while_importing)?;
            let models = |place: ModelPlace<'_>| model_file(&*folder, &*self.library, place);
            let Reading { item, left_out } = read_project(&name, &|file| folder.read(file), &models)?;
            let import = Import::new(&writer.model.project, item, &*self.library, &name)?;
            let commands = import.commands();
            let outcome = self.change(&mut writer, actor, &commands, Some("Import KiCad project".to_owned()))?;
            let Import { circuit, board, differences, .. } = import;
            let (circuit, board) = (circuit.map(|circuit| circuit.id), board.map(|board| board.id));
            Ok(OpenedKicad { outcome, circuit, board, left_out, differences })
        })
    }
}

impl Model {
    /// With its board, if there is one.
    pub fn circuit_for_kicad(
        &self,
        id: CircuitId,
        folder: &Path,
        copies: &dyn ProjectRepository,
    ) -> Result<Contents, SessionError> {
        let board = self.project.boards.iter().find(|board| board.circuit == Some(id));
        self.for_kicad(Some(id), board.map(|board| board.id), folder, copies)
    }

    /// With its circuit, if there is one.
    pub fn board_for_kicad(
        &self,
        id: BoardId,
        folder: &Path,
        copies: &dyn ProjectRepository,
    ) -> Result<Contents, SessionError> {
        self.for_kicad(self.board(id)?.board.circuit, Some(id), folder, copies)
    }

    /// The project is called like its folder, as KiCad does it itself. `copies` has the 3D shapes that came from files.
    fn for_kicad(
        &self,
        circuit: Option<CircuitId>,
        board: Option<BoardId>,
        folder: &Path,
        copies: &dyn ProjectRepository,
    ) -> Result<Contents, SessionError> {
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        let circuit = circuit.map(|id| self.circuit(id)).transpose()?;
        let board = board.map(|id| self.settled_board(id)).transpose()?;
        let SavedProject { files, shapes, mut left_out } =
            write_project(&name, circuit.map(AsRef::as_ref), board.map(AsRef::as_ref), &self.project.footprints)?;
        let mut files: FolderFiles = files.into_iter().map(|file| (file.path, file.bytes)).collect();
        for SavedShape { path, copy } in shapes {
            match copies.read_import(&copy) {
                Ok(bytes) => drop(files.insert(path, bytes)),
                Err(error) => {
                    tracing::warn!(%error, "a 3D shape cannot be saved for KiCad");
                    let what = "3D shapes whose files cannot be read".to_owned();
                    left_out.push(LeftOut { file: path, what, count: 1, line: 0 });
                }
            }
        }
        Ok(Contents { data: Data::Folder(files), left_out, ..Contents::default() })
    }
}

/// Fails with the reason, in words that go on behind the name of the file.
fn model_file(folder: &dyn SourceFolder, library: &dyn PartSource, place: ModelPlace<'_>) -> Result<Vec<u8>, String> {
    let path = match place {
        ModelPlace::Project(path) => path,
        ModelPlace::KicadSymbols(name) => return library.kicad_model_file(name).map_err(|error| error.to_string()),
    };
    folder.read_at_most(path, allsmith_model_reader::MAX_BYTES as u64).map_err(|error| match error {
        StoreError::OutsideProject { .. } => "it lies outside the folder of the project".to_owned(),
        StoreError::TooLarge { .. } => "it is larger than 2 MB".to_owned(),
        StoreError::Io { source, .. } if source.kind() == io::ErrorKind::NotFound => "there is no such file".to_owned(),
        other => other.to_string(),
    })
}

/// KiCad calls all files of a project after the project.
pub fn kicad_project_name(path: &Path) -> Result<String, SessionError> {
    let ending = path.extension().unwrap_or_default();
    let is_known = ["kicad_pro", "kicad_sch", "kicad_pcb"].iter().any(|known| ending.eq_ignore_ascii_case(known));
    match path.file_stem().and_then(|stem| stem.to_str()) {
        Some(name) if is_known => Ok(name.to_owned()),
        _ => {
            let message = "a project of KiCad is opened by its .kicad_pro, .kicad_sch or .kicad_pcb file";
            Err(SessionError::new(ErrorCode::InvalidArgs, message).with_details(json!({ "field": "path" })))
        }
    }
}

/// KiCad's documents, with the ids that their parts have in the open project.
struct Import {
    shelf: Shelf,
    circuit: Option<Circuit>,
    board: Option<Board>,
    differences: Vec<Difference>,
}

impl Import {
    fn new(project: &Project, kicad: KicadProject, library: &dyn PartSource, name: &str) -> Result<Self, SessionError> {
        let KicadProject { mut circuit, mut board, symbols, footprints, models, pads, wanted, mut differences } = kicad;
        let mut shelf = Shelf::new(project.catalog());
        let symbols: BTreeMap<_, _> = symbols.into_iter().map(|item| (item.id, shelf.take_symbol(item))).collect();
        let footprints: BTreeMap<_, _> =
            footprints.into_iter().map(|item| (item.id, shelf.take_footprint(item).id)).collect();
        let models: BTreeMap<_, _> =
            models.into_iter().map(|item| (item.id, shelf.take_simulation_model(item).id)).collect();
        let copy_of = |footprint: &mut FootprintId| {
            if let Some(copy) = footprints.get(footprint) {
                *footprint = *copy;
            }
        };
        if let Some(circuit) = &mut circuit {
            for page in &mut circuit.pages {
                for supply in &mut Arc::make_mut(page).supplies {
                    let supply = Arc::make_mut(supply);
                    supply.symbol = symbols.get(&supply.symbol).map_or(supply.symbol, |copy| copy.id);
                }
            }
            let mut from_library = FromLibrary { library, shelf: &mut shelf, asked: BTreeMap::new() };
            for component in &mut circuit.components {
                let component = Arc::make_mut(component);
                component.symbol = symbols.get(&component.symbol).map_or(component.symbol, |copy| copy.id);
                component.footprint.iter_mut().for_each(copy_of);
                if let Some(ComponentSimulation::Model { model, .. }) = &mut component.simulation {
                    *model = models.get(model).copied().unwrap_or(*model);
                }
                if let Some(footprint) = wanted.get(&component.id) {
                    component.footprint = from_library.footprint(footprint);
                    if component.footprint.is_none() {
                        let (reference, footprint) = (component.reference.clone(), footprint.clone());
                        differences.push(Difference::NoFootprint { reference, footprint });
                    }
                }
            }
            circuit.name = document_name(name);
        }
        if let Some(board) = &mut board {
            for loose in &mut board.loose {
                copy_of(&mut Arc::make_mut(loose).footprint);
            }
            board.name = document_name(name);
        }
        if let (Some(circuit), Some(board)) = (&circuit, &mut board) {
            let symbols = symbols.into_values().map(|symbol| (symbol.id, symbol)).collect();
            let (adopted, others) = adopt(board, &pads, circuit, &symbols)?;
            *board = adopted;
            let reference = |id: ComponentId| circuit.component(id).map(|component| component.reference.clone());
            differences.extend(others.into_iter().map(|other| Difference::Net {
                reference: reference(other.component).unwrap_or_default(),
                pad: other.pad,
                circuit: other.circuit,
                board: other.board,
            }));
        }
        Ok(Self { shelf, circuit, board, differences })
    }

    fn commands(&self) -> Vec<Command> {
        let symbols = self.shelf.new_symbols().iter().map(|symbol| Command::AddSymbol { symbol: Arc::clone(symbol) });
        let footprints = self.shelf.new_footprints().iter();
        let footprints = footprints.map(|footprint| Command::AddFootprint { footprint: Arc::clone(footprint) });
        let models = self.shelf.new_simulation_models().iter();
        let models = models.map(|model| Command::AddSimulationModel { simulation_model: Arc::clone(model) });
        let circuit = self.circuit.iter().map(|circuit| Command::AddCircuit { circuit: Arc::new(circuit.clone()) });
        let board = self.board.iter().map(|board| Command::AddBoard { board: Arc::new(board.clone()) });
        symbols.chain(footprints).chain(models).chain(circuit).chain(board).collect()
    }
}

fn document_name(name: &str) -> String {
    name_from(name).unwrap_or_else(|| "KiCad project".to_owned())
}

/// The footprints that a schematic only names (D41).
struct FromLibrary<'a> {
    library: &'a dyn PartSource,
    shelf: &'a mut Shelf,
    asked: BTreeMap<LibraryRef, Option<FootprintId>>,
}

impl FromLibrary<'_> {
    fn footprint(&mut self, name: &LibraryRef) -> Option<FootprintId> {
        if let Some(known) = self.asked.get(name) {
            return *known;
        }
        let found = match self.library.footprint(name) {
            Ok(footprint) => {
                let footprint = Footprint { source: Some(name.clone()), ..footprint };
                Some(self.shelf.take_footprint(footprint).id)
            }
            Err(LibraryError::NotFound { .. }) => None,
            Err(error) => {
                tracing::warn!(%error, "a footprint of a KiCad project cannot be copied from the library");
                None
            }
        };
        self.asked.insert(name.clone(), found);
        found
    }
}
