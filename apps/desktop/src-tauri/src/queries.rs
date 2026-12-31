//! Read-only questions about the open project.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use allsmith_doc_model::{AssemblyId, BoardId, CircuitId, ComponentId, FootprintId, Member, ModelRef};
use allsmith_electronics_model::{Length, LibraryRef, NetName};
use allsmith_kernel_proto::Topology;
use allsmith_session::{
    BoardFigures, BomRow, BoxedComponent, Cable, CaseChoices, CasePlan, Channels, CheckedItem, InterferenceReport,
    JlcpcbKind, KnownPlug, Lifted, MeasuredPair, MeasuredThing, NewReference, NumberOrder, PlugName, ProblemCounts,
    Problems, SceneRequest, SessionError, SimilarPart, TrackPreview, TrackRequest, Weight,
};
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use crate::{background, meshes::ShownModel, state::Desktop};

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, export_to = "desktop/")]
pub struct ShownTopology {
    #[ts(type = "number")]
    pub revision: u64,
    pub topology: Arc<Topology>,
}

#[tauri::command]
pub async fn query_topology(desktop: State<'_, Arc<Desktop>>, of: Member) -> Result<ShownTopology, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || {
        let view = session.view();
        Ok(ShownTopology { revision: view.revision(), topology: view.topology(of)? })
    })
    .await
}

#[tauri::command]
pub async fn query_interference(
    desktop: State<'_, Arc<Desktop>>,
    assembly: AssemblyId,
    gap: f64,
) -> Result<InterferenceReport, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.view().interference(assembly, gap)).await
}

/// How two faces, edges, parts or components lie to each other.
#[tauri::command]
pub async fn query_measure(
    desktop: State<'_, Arc<Desktop>>,
    model: ModelRef,
    a: MeasuredThing,
    b: MeasuredThing,
) -> Result<MeasuredPair, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.view().measure(model, &a, &b)).await
}

#[tauri::command]
pub async fn query_weight(desktop: State<'_, Arc<Desktop>>, model: ModelRef) -> Result<Weight, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.view().weight(model)).await
}

/// KiCad's footprints whose 3D shapes fit on these, the best first.
#[tauri::command]
pub async fn query_similar_shapes(
    desktop: State<'_, Arc<Desktop>>,
    footprints: Vec<FootprintId>,
) -> Result<BTreeMap<FootprintId, Vec<SimilarPart>>, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.view().similar_shapes(&footprints)).await
}

/// How high such a shape is, in millimetres. Its file has to be read for that.
#[tauri::command]
pub async fn query_similar_height(
    desktop: State<'_, Arc<Desktop>>,
    footprint: FootprintId,
    like: LibraryRef,
) -> Result<Length, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.view().similar_height(footprint, &like)).await
}

/// The components on a board, or on the boards of an assembly, that have no 3D shape of their own, and why.
#[tauri::command]
pub async fn query_boxed_components(
    desktop: State<'_, Arc<Desktop>>,
    model: ShownModel,
) -> Result<Vec<BoxedComponent>, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || match model {
        ShownModel::Part(_) => Ok(Vec::new()),
        ShownModel::Assembly(assembly) => session.view().boxed_components(assembly),
        ShownModel::Board(board) => session.view().boxes_on_board(board),
    })
    .await
}

#[tauri::command]
pub async fn query_bill_of_materials(
    desktop: State<'_, Arc<Desktop>>,
    assembly: AssemblyId,
) -> Result<Vec<BomRow>, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.view().bill_of_materials(assembly)).await
}

/// What there is on a board, in numbers.
#[tauri::command]
pub async fn query_board_figures(
    desktop: State<'_, Arc<Desktop>>,
    board: BoardId,
) -> Result<BoardFigures, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.view().board_figures(board)).await
}

/// What a case around a board would be like. Waits for the 3D shapes on it.
#[tauri::command]
pub async fn query_case(
    desktop: State<'_, Arc<Desktop>>,
    board: BoardId,
    choices: CaseChoices,
) -> Result<CasePlan, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.view().plan_case(board, &choices)).await
}

/// Groups that are wired like these components, for the user to choose from.
#[tauri::command]
pub async fn query_channels(
    desktop: State<'_, Arc<Desktop>>,
    board: BoardId,
    components: Vec<String>,
) -> Result<Channels, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.view().channels(board, &components)).await
}

/// What components would be called if they were renumbered, for the user to see before.
#[tauri::command]
pub async fn query_renumbered(
    desktop: State<'_, Arc<Desktop>>,
    circuit: CircuitId,
    order: NumberOrder,
    only: Option<BTreeSet<ComponentId>>,
) -> Result<Vec<NewReference>, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.view().renumbered(circuit, order, only.as_ref())).await
}

/// Everything in the project that looks like a plug.
#[tauri::command]
pub async fn query_plugs(desktop: State<'_, Arc<Desktop>>) -> Result<Vec<KnownPlug>, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || Ok(session.view().plugs())).await
}

/// What a cable between two plugs would connect.
#[tauri::command]
pub async fn query_cable(
    desktop: State<'_, Arc<Desktop>>,
    one: PlugName,
    other: PlugName,
    reversed: bool,
) -> Result<Cable, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.view().cable(&one, &other, reversed)).await
}

/// What JLCPCB can solder on a board. One with errors is refused, unless the user wants its files `despite_problems`.
#[tauri::command]
pub async fn query_jlcpcb_kinds(
    desktop: State<'_, Arc<Desktop>>,
    board: BoardId,
    despite_problems: bool,
) -> Result<Vec<JlcpcbKind>, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.view().jlcpcb_kinds(board, despite_problems)).await
}

/// The nets of what a scene shows under these names, in their order. Null for what belongs to none.
#[tauri::command]
pub async fn query_nets(
    desktop: State<'_, Arc<Desktop>>,
    request: SceneRequest,
    items: Vec<String>,
) -> Result<Vec<Option<NetName>>, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || {
        let view = session.view();
        items.iter().map(|item| view.net_of(&request, item)).collect()
    })
    .await
}

/// What the window needs to know of things on a board that the user begins to move.
#[tauri::command]
pub async fn query_lifted(
    desktop: State<'_, Arc<Desktop>>,
    board: BoardId,
    items: Vec<String>,
) -> Result<Lifted, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.view().lift(board, &items)).await
}

/// What a click would lay. Changes nothing.
#[tauri::command]
pub async fn query_track(
    desktop: State<'_, Arc<Desktop>>,
    board: BoardId,
    request: TrackRequest,
) -> Result<TrackPreview, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.view().preview_track(board, &request)).await
}

/// What the checks have found, as far as it is known by now.
#[tauri::command]
pub async fn query_problems(desktop: State<'_, Arc<Desktop>>, item: CheckedItem) -> Result<Problems, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || session.view().problems(item)).await
}

/// How much is wrong with every circuit and board, as far as it is known by now.
#[tauri::command]
pub async fn query_problem_counts(desktop: State<'_, Arc<Desktop>>) -> Result<Vec<ProblemCounts>, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || Ok(session.view().problem_counts())).await
}
