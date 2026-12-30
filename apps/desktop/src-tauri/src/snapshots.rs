//! Sends the web view only the documents that it does not have yet.
//!
//! The app remembers the version that it sent last. As long as the web view has that one, the next answer holds only
//! what became different, because a large board alone is several megabytes of JSON.

use std::{
    collections::{BTreeMap, HashMap},
    hash::Hash,
    sync::{Arc, Mutex, PoisonError},
};

use allsmith_doc_model::{
    AssemblyId, BoardId, CircuitId, DrawingId, FootprintId, PartId, Project, SimulationModelId, SymbolId,
};
use allsmith_session::{SessionError, Snapshot};
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use crate::{background, state::Desktop};

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, export_to = "desktop/")]
pub struct SnapshotUpdate {
    /// Without the documents, and the states of documents, that the web view has.
    pub snapshot: Snapshot,
    pub documents: DocumentIds,
}

/// Every document of the project in its order. Anything else that the web view still holds is gone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "desktop/")]
pub struct DocumentIds {
    pub parts: Vec<PartId>,
    pub assemblies: Vec<AssemblyId>,
    pub drawings: Vec<DrawingId>,
    pub circuits: Vec<CircuitId>,
    pub boards: Vec<BoardId>,
    pub symbols: Vec<SymbolId>,
    pub footprints: Vec<FootprintId>,
    pub simulation_models: Vec<SimulationModelId>,
}

/// The version of one open project that the web view got last.
#[derive(Debug, Default)]
pub struct Shown(Mutex<Option<Arc<Snapshot>>>);

impl Shown {
    /// `known` is the revision that the web view has.
    pub fn update(&self, now: Arc<Snapshot>, known: Option<u64>) -> SnapshotUpdate {
        let mut shown = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let before = shown.replace(Arc::clone(&now)).filter(|before| Some(before.revision) == known);
        difference(&now, before.as_deref())
    }
}

fn difference(now: &Snapshot, before: Option<&Snapshot>) -> SnapshotUpdate {
    let nothing = Project::new(String::new());
    let (new, old) = (&*now.project, before.map_or(&nothing, |before| &*before.project));
    let (part_ids, parts) = split(&new.parts, &old.parts, |part| part.id, PartialEq::eq);
    let (assembly_ids, assemblies) = split(&new.assemblies, &old.assemblies, |assembly| assembly.id, PartialEq::eq);
    let (drawing_ids, drawings) = split(&new.drawings, &old.drawings, |drawing| drawing.id, PartialEq::eq);
    let (circuit_ids, circuits) = split(&new.circuits, &old.circuits, |circuit| circuit.id, Arc::ptr_eq);
    let (board_ids, boards) = split(&new.boards, &old.boards, |board| board.id, Arc::ptr_eq);
    let (symbol_ids, symbols) = split(&new.symbols, &old.symbols, |symbol| symbol.id, Arc::ptr_eq);
    let (footprint_ids, footprints) = split(&new.footprints, &old.footprints, |footprint| footprint.id, Arc::ptr_eq);
    let (simulation_model_ids, simulation_models) =
        split(&new.simulation_models, &old.simulation_models, |model| model.id, Arc::ptr_eq);
    let project = Project {
        name: new.name.clone(),
        units: new.units,
        numbers: new.numbers.clone(),
        parts,
        assemblies,
        drawings,
        circuits,
        boards,
        symbols,
        footprints,
        simulation_models,
    };
    SnapshotUpdate {
        snapshot: Snapshot {
            revision: now.revision,
            dirty: now.dirty,
            unprotected: now.unprotected,
            project: Arc::new(project),
            parts: changed_states(&now.parts, before.map(|before| &before.parts)),
            assemblies: changed_states(&now.assemblies, before.map(|before| &before.assemblies)),
            undo: now.undo.clone(),
            redo: now.redo.clone(),
        },
        documents: DocumentIds {
            parts: part_ids,
            assemblies: assembly_ids,
            drawings: drawing_ids,
            circuits: circuit_ids,
            boards: board_ids,
            symbols: symbol_ids,
            footprints: footprint_ids,
            simulation_models: simulation_model_ids,
        },
    }
}

/// The ids of all documents, and the documents that are new or different.
fn split<I: Eq + Hash, D: Clone>(
    new: &[D],
    old: &[D],
    id: impl Fn(&D) -> I,
    is_same: impl Fn(&D, &D) -> bool,
) -> (Vec<I>, Vec<D>) {
    let old: HashMap<I, &D> = old.iter().map(|document| (id(document), document)).collect();
    let is_known = |document: &&D| old.get(&id(document)).is_some_and(|known| is_same(known, document));
    (new.iter().map(&id).collect(), new.iter().filter(|document| !is_known(document)).cloned().collect())
}

fn changed_states<I: Ord + Copy, S: PartialEq + Clone>(
    new: &BTreeMap<I, S>,
    old: Option<&BTreeMap<I, S>>,
) -> BTreeMap<I, S> {
    let is_known = |id: &I, state: &S| old.and_then(|old| old.get(id)) == Some(state);
    new.iter().filter(|(id, state)| !is_known(id, state)).map(|(id, state)| (*id, state.clone())).collect()
}

/// `known` is the revision that the web view has, if any.
#[tauri::command]
pub async fn query_snapshot(
    desktop: State<'_, Arc<Desktop>>,
    known: Option<u64>,
) -> Result<SnapshotUpdate, SessionError> {
    let project = desktop.projects.opened()?;
    background::run(move || Ok(project.shown.update(project.session.snapshot(), known))).await
}
