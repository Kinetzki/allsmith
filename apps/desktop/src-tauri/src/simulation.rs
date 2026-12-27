//! The simulator in the window. Its progress arrives as events.

use std::{
    collections::BTreeSet,
    ops::RangeInclusive,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use allsmith_doc_model::{CircuitId, ComponentId, JobId, TestSetupId};
use allsmith_electronics_model::{DataSheetKind, data_sheet_kinds};
use allsmith_session::{
    Actor, ErrorCode, ExportFormat, GivenModel, ModelRequest, ModelSource, ModelsInFile, SessionError, StatedPins,
};
use allsmith_simulation_jobs::{
    CurvesRequest, Recorded, Setup, ShownCurves, SimulatedPart, SimulationReport, SimulationRequest, SimulationResults,
    TableRequest, roles,
};
use serde::Serialize;
use tauri::{AppHandle, Runtime, State};
use ts_rs::TS;

use crate::{background, dialogs, project::OpenProject, state::Desktop};

/// For each curve. No screen shows more.
const POINTS: RangeInclusive<usize> = 4..=5_000;

/// Files with models that the user has picked. The web view can name no others.
#[derive(Default)]
pub struct PickedFiles(Mutex<BTreeSet<PathBuf>>);

impl PickedFiles {
    fn add(&self, path: PathBuf) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).insert(path);
    }

    fn contains(&self, path: &Path) -> bool {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).contains(path)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "desktop/")]
pub struct PickedModels {
    /// To be named when one of its models is given to a component.
    pub path: PathBuf,
    pub models: ModelsInFile,
}

/// Returns as soon as the simulation runs or stands in line.
#[tauri::command]
pub async fn simulation_start(
    desktop: State<'_, Arc<Desktop>>,
    circuit: CircuitId,
    test_setup: TestSetupId,
) -> Result<SimulationReport, SessionError> {
    let project = desktop.projects.opened()?;
    let request = SimulationRequest { actor: Actor::User, circuit, setup: Setup::Saved(test_setup) };
    background::run(move || project.simulations.start(request)).await
}

/// Whoever started it. An event tells when it is over.
#[tauri::command]
pub async fn simulation_stop(desktop: State<'_, Arc<Desktop>>, job: JobId) -> Result<(), SessionError> {
    let project = desktop.projects.opened()?;
    background::run(move || project.simulations.stop(job)).await
}

/// Also when an agent has simulated last.
#[tauri::command]
pub async fn simulation_results(
    desktop: State<'_, Arc<Desktop>>,
    circuit: CircuitId,
    test_setup: TestSetupId,
) -> Result<SimulationResults, SessionError> {
    let project = desktop.projects.opened()?;
    background::run(move || project.simulations.results(circuit, test_setup)).await
}

/// All that were recorded when `of` is empty, of all runs without `runs`, and for the whole time without `part`.
#[tauri::command]
pub async fn simulation_curves(
    desktop: State<'_, Arc<Desktop>>,
    job: JobId,
    of: Vec<Recorded>,
    runs: Option<Vec<usize>>,
    part: Option<[f64; 2]>,
    points: usize,
) -> Result<ShownCurves, SessionError> {
    if !POINTS.contains(&points) {
        let message = format!("points: from {} to {}", POINTS.start(), POINTS.end());
        return Err(SessionError::new(ErrorCode::InvalidArgs, message));
    }
    let project = desktop.projects.opened()?;
    let request = CurvesRequest { of, runs: runs.unwrap_or_default(), part, points };
    background::run(move || project.simulations.curves(job, &request)).await
}

/// Writes every point of these curves into a file for a spreadsheet, or of all when `of` is empty. Returns where it is,
/// or nothing when cancelled.
#[tauri::command]
pub async fn simulation_export<R: Runtime>(
    app: AppHandle<R>,
    desktop: State<'_, Arc<Desktop>>,
    job: JobId,
    of: Vec<Recorded>,
    part: Option<[f64; 2]>,
) -> Result<Option<PathBuf>, SessionError> {
    let project = desktop.projects.opened()?;
    background::run(move || {
        let pick = |name: &str| dialogs::pick_export_file(&app, name, ExportFormat::Csv);
        export_picked(&project, job, &TableRequest { of, part }, pick)
    })
    .await
}

/// `pick` proposes this name to the user. What cannot be written is refused before that.
pub fn export_picked(
    project: &OpenProject,
    job: JobId,
    request: &TableRequest,
    pick: impl FnOnce(&str) -> Result<Option<PathBuf>, SessionError>,
) -> Result<Option<PathBuf>, SessionError> {
    let table = project.simulations.table(job, request)?;
    let SimulationReport { circuit, test_setup, .. } = project.simulations.wait(job, Duration::ZERO)?;
    let snapshot = project.session.snapshot();
    // Both can have been deleted since.
    let circuit = snapshot.project.circuit(circuit);
    let setup = circuit.and_then(|circuit| circuit.test_setups.iter().find(|saved| Some(saved.id) == test_setup));
    let names = circuit.map(|circuit| &*circuit.name).into_iter().chain(setup.map(|setup| &*setup.name));
    let Some(path) = pick(&names.collect::<Vec<_>>().join(", "))? else { return Ok(None) };
    let is_agreed = true;
    project.session.write_table(Actor::User, &path, &table, is_agreed).map(Some)
}

/// How each component of the circuit is simulated, whatever the test setup is.
#[tauri::command]
pub async fn simulation_parts(
    desktop: State<'_, Arc<Desktop>>,
    circuit: CircuitId,
) -> Result<Vec<SimulatedPart>, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || Ok(roles(&*session.view().circuit(circuit)?))).await
}

/// What to ask somebody who describes a part by its data sheet.
#[tauri::command]
pub fn simulation_data_sheets() -> Vec<DataSheetKind> {
    data_sheet_kinds()
}

/// Asks for a file with models and shows what is in it. Returns nothing when cancelled.
#[tauri::command]
pub async fn simulation_open_models<R: Runtime>(
    app: AppHandle<R>,
    desktop: State<'_, Arc<Desktop>>,
) -> Result<Option<PickedModels>, SessionError> {
    let project = desktop.projects.opened()?;
    background::run(move || match dialogs::pick_simulation_models(&app)? {
        Some(path) => models_in_picked(&project, path).map(Some),
        None => Ok(None),
    })
    .await
}

/// From now on the web view can name this file.
pub fn models_in_picked(project: &OpenProject, path: PathBuf) -> Result<PickedModels, SessionError> {
    let models = project.session.models_in_file(Actor::User, &path)?;
    project.picked_models.add(path.clone());
    Ok(PickedModels { path, models })
}

#[tauri::command]
pub async fn simulation_give_model(
    desktop: State<'_, Arc<Desktop>>,
    circuit: CircuitId,
    components: Vec<ComponentId>,
    and_alike: bool,
    source: ModelSource,
    pins: Option<Vec<StatedPins>>,
) -> Result<GivenModel, SessionError> {
    let project = desktop.projects.opened()?;
    if let ModelSource::File { path, .. } = &source
        && !project.picked_models.contains(path)
    {
        return Err(SessionError::new(ErrorCode::InvalidArgs, "that file was not picked in this project"));
    }
    let actor = Actor::User;
    let request = ModelRequest { actor, base_revision: None, circuit, components, and_alike, source, pins };
    background::run(move || project.session.give_simulation_model(request)).await
}
