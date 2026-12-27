//! From documents to files and back.

use std::{convert::Infallible, fs, path::Path, sync::Arc};

use allsmith_doc_model::Project;
use allsmith_electronics_builder::{ElectronicsState, SolveSketch, adopt, update};
use allsmith_electronics_model::{Board, Circuit, Footprint, Symbol, testing::Sample};
use allsmith_electronics_state::{BoardState, CircuitState};
use allsmith_kicad_format::{
    KicadProject, ModelPlace, Reading, SavedProject, read_project, testing::kicad, write_project,
};

/// Of parts that have none.
const NO_SKETCHES: SolveSketch<'static> = &|_, _| Err("there is none".to_owned());

/// The board as it is ready for saving.
pub fn settled(sample: &Sample, board: Board) -> Arc<BoardState> {
    settled_with(sample, sample.footprints.clone(), board)
}

pub fn settled_with(sample: &Sample, footprints: Vec<Arc<Footprint>>, board: Board) -> Arc<BoardState> {
    let mut project = Project::new("Sample");
    project.symbols = sample.symbols.clone();
    project.footprints = footprints;
    project.circuits = vec![Arc::new(sample.circuit.clone())];
    project.boards = vec![Arc::new(board)];
    let state = update(&project, &ElectronicsState::default(), NO_SKETCHES);
    let version = &state.boards[&project.boards[0].id];
    Arc::clone(version.settle(&|| true).expect("the result is wanted"))
}

pub fn file<'a>(saved: &'a SavedProject, path: &str) -> Option<&'a str> {
    Some(std::str::from_utf8(bytes(saved, path)?).unwrap())
}

fn bytes<'a>(saved: &'a SavedProject, path: &str) -> Option<&'a [u8]> {
    Some(&saved.files.iter().find(|file| file.path == path)?.bytes)
}

/// That of the files, which the name of the project became.
pub fn name(saved: &SavedProject) -> &str {
    let mut names = saved.files.iter().filter_map(|file| file.path.strip_suffix(".kicad_pro"));
    names.next().expect("every project has its settings")
}

pub fn read_again(saved: &SavedProject) -> Reading<KicadProject> {
    let read = |path: &str| Ok::<_, Infallible>(bytes(saved, path).map(<[u8]>::to_vec));
    let models = |place: ModelPlace<'_>| match place {
        ModelPlace::Project(path) => {
            bytes(saved, path).map(<[u8]>::to_vec).ok_or_else(|| "there is no such file".to_owned())
        }
        ModelPlace::KicadSymbols(_) => Err("a saved project has all of its models".to_owned()),
    };
    read_project(name(saved), &read, &models).unwrap()
}

/// What was left out, and how often.
pub fn summary(saved: &SavedProject) -> Vec<(&str, u32)> {
    saved.left_out.iter().map(|entry| (entry.what.as_str(), entry.count)).collect()
}

/// Without the heights, which the footprints of most samples have.
pub fn losses(saved: &SavedProject) -> Vec<(&str, u32)> {
    summary(saved).into_iter().filter(|(what, _)| *what != "heights of components").collect()
}

pub fn put_into(folder: &Path, saved: &SavedProject) {
    for file in &saved.files {
        let place = folder.join(&file.path);
        fs::create_dir_all(place.parent().unwrap()).unwrap();
        fs::write(place, &file.bytes).unwrap();
    }
}

/// A circuit, its board and their parts.
pub struct Documents {
    pub footprints: Vec<Arc<Footprint>>,
    circuit: Arc<Circuit>,
    state: ElectronicsState,
    board: Option<Arc<Board>>,
}

impl Documents {
    /// Of the parts and models of a project.
    fn new(parts: Project, circuit: Arc<Circuit>, board: Option<Arc<Board>>) -> Self {
        let circuits = vec![Arc::clone(&circuit)];
        let project = Project { circuits, boards: board.iter().cloned().collect(), ..parts };
        let state = update(&project, &ElectronicsState::default(), NO_SKETCHES);
        Self { footprints: project.footprints, circuit, state, board }
    }

    pub fn circuit(&self) -> Arc<CircuitState> {
        Arc::clone(&self.state.circuits[&self.circuit.id])
    }

    /// Ready for saving.
    pub fn board(&self) -> Option<Arc<BoardState>> {
        let version = &self.state.boards[&self.board.as_ref()?.id];
        Some(Arc::clone(version.settle(&|| true).expect("the result is wanted")))
    }

    pub fn save(&self) -> SavedProject {
        write_project("Sample", Some(&self.circuit()), self.board().as_deref(), &self.footprints).unwrap()
    }
}

/// With what the copper on the board is called in the circuit.
impl From<KicadProject> for Documents {
    fn from(project: KicadProject) -> Self {
        let KicadProject { circuit, board, symbols, footprints, models, pads, .. } = project;
        let circuit = Arc::new(circuit.expect("the project has a schematic"));
        let symbols: Vec<Arc<Symbol>> = symbols.into_iter().map(Arc::new).collect();
        let by_id = symbols.iter().map(|symbol| (symbol.id, Arc::clone(symbol))).collect();
        let board = board.map(|board| Arc::new(adopt(&board, &pads, &circuit, &by_id).unwrap().0));
        let footprints = footprints.into_iter().map(Arc::new).collect();
        let simulation_models = models.into_iter().map(Arc::new).collect();
        Self::new(Project { symbols, footprints, simulation_models, ..Project::new("Sample") }, circuit, board)
    }
}

pub fn documents_of(sample: &Sample, board: Option<Board>) -> Documents {
    let Sample { symbols, footprints, simulation_models, circuit } = sample.clone();
    let parts = Project { symbols, footprints, simulation_models, ..Project::new("Sample") };
    Documents::new(parts, Arc::new(circuit), board.map(Arc::new))
}

/// The project that a file of KiCad belongs to.
pub fn read_from(path: &Path) -> KicadProject {
    read_some(path, |_| true)
}

/// The same with nothing but the files that are wanted.
pub fn read_some(path: &Path, is_wanted: impl Fn(&str) -> bool) -> KicadProject {
    let folder = path.parent().unwrap();
    let read = |file: &str| Ok::<_, Infallible>(fs::read(folder.join(file)).ok().filter(|_| is_wanted(file)));
    let models = |place: ModelPlace<'_>| {
        let file = match place {
            ModelPlace::Project(file) => folder.join(file),
            ModelPlace::KicadSymbols(file) => kicad().join("share/kicad/symbols").join(file),
        };
        fs::read(file).map_err(|error| error.to_string())
    };
    read_project(path.file_stem().unwrap().to_str().unwrap(), &read, &models).unwrap().item
}
