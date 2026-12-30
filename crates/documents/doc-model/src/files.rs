//! Converts a project to and from its JSON files: `project.json` plus one file per document.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Display,
    sync::Arc,
};

use allsmith_electronics_model::files::{self as electronics, DocumentFile};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use uuid::Uuid;

use crate::{
    AssemblyId, BoardId, CircuitId, DisplayUnits, DocError, DrawingId, FootprintId, NamedNumber, PartId, Project,
    SCHEMA_VERSION, SimulationModelId, SymbolId,
    apply::{follow, work_out},
    formulas::{Results, end_unknown},
    lookup::Identified,
    validate::{numbers, project as check, values},
};

/// Relative path with forward slashes to file content.
pub type ProjectFiles = BTreeMap<String, String>;

const PROJECT_FILE: &str = "project.json";
const PARTS: &str = "parts";
const ASSEMBLIES: &str = "assemblies";
const DRAWINGS: &str = "drawings";
const CIRCUITS: &str = "circuits";
const BOARDS: &str = "boards";
const SYMBOLS: &str = "symbols";
const FOOTPRINTS: &str = "footprints";
const SIMULATION_MODELS: &str = "simulation-models";

/// Lists whose items must carry an id in a file. Commands may leave ids out, files may not,
/// because a generated one would differ on every load. In circuits and boards ids are never optional.
const IDENTIFIED_LISTS: [&str; 8] =
    ["features", "entities", "constraints", "instances", "joints", "views", "dimensions", "notes"];

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Index {
    schema_version: u32,
    name: String,
    units: DisplayUnits,
    /// A project without any keeps the file that it had before there were numbers (Q45).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    numbers: Vec<NamedNumber>,
    parts: Vec<PartId>,
    assemblies: Vec<AssemblyId>,
    drawings: Vec<DrawingId>,
    circuits: Vec<CircuitId>,
    boards: Vec<BoardId>,
    symbols: Vec<SymbolId>,
    footprints: Vec<FootprintId>,
    simulation_models: Vec<SimulationModelId>,
}

/// The output is stable: equal projects always give identical text.
pub fn to_files(project: &Project) -> ProjectFiles {
    let index = Index {
        schema_version: SCHEMA_VERSION,
        name: project.name.clone(),
        units: project.units,
        numbers: project.numbers.clone(),
        parts: project.parts.iter().map(|part| part.id).collect(),
        assemblies: project.assemblies.iter().map(|assembly| assembly.id).collect(),
        drawings: project.drawings.iter().map(|drawing| drawing.id).collect(),
        circuits: project.circuits.iter().map(|circuit| circuit.id).collect(),
        boards: project.boards.iter().map(|board| board.id).collect(),
        symbols: project.symbols.iter().map(|symbol| symbol.id).collect(),
        footprints: project.footprints.iter().map(|footprint| footprint.id).collect(),
        simulation_models: project.simulation_models.iter().map(|model| model.id).collect(),
    };
    let mut files = ProjectFiles::from([(PROJECT_FILE.to_owned(), pretty(&index))]);
    files.extend(project.parts.iter().map(|part| (path(PARTS, part.id), pretty(part))));
    files.extend(project.assemblies.iter().map(|assembly| (path(ASSEMBLIES, assembly.id), pretty(assembly))));
    files.extend(project.drawings.iter().map(|drawing| (path(DRAWINGS, drawing.id), pretty(drawing))));
    files.extend(written(CIRCUITS, &project.circuits));
    files.extend(written(BOARDS, &project.boards));
    files.extend(written(SYMBOLS, &project.symbols));
    files.extend(written(FOOTPRINTS, &project.footprints));
    files.extend(written(SIMULATION_MODELS, &project.simulation_models));
    files
}

fn written<T: Identified + DocumentFile>(folder: &str, documents: &[Arc<T>]) -> impl Iterator<Item = (String, String)> {
    documents.iter().map(move |document| (path(folder, document.id()), electronics::write(&**document)))
}

/// Older format versions are upgraded.
pub fn from_files(files: &ProjectFiles) -> Result<Project, DocError> {
    checked(read(read_index(files)?, files)?)
}

/// Like `from_files`, for files from two versions of a project. The documents that are there count, whatever
/// `project.json` lists: those that it lists come first, in its order. A formula with a number that is gone ends.
pub fn from_mixed_files(files: &ProjectFiles) -> Result<Project, DocError> {
    let mut index = read_index(files)?;
    relist(files, PARTS, &mut index.parts, PartId);
    relist(files, ASSEMBLIES, &mut index.assemblies, AssemblyId);
    relist(files, DRAWINGS, &mut index.drawings, DrawingId);
    relist(files, CIRCUITS, &mut index.circuits, CircuitId);
    relist(files, BOARDS, &mut index.boards, BoardId);
    relist(files, SYMBOLS, &mut index.symbols, SymbolId);
    relist(files, FOOTPRINTS, &mut index.footprints, FootprintId);
    relist(files, SIMULATION_MODELS, &mut index.simulation_models, SimulationModelId);
    let mut project = read(index, files)?;
    let results = Results::of(&project.numbers);
    project.parts.iter_mut().flat_map(|part| &mut part.features).for_each(|step| end_unknown(step, &results));
    checked(project)
}

fn relist<Id: Copy + PartialEq + Display>(
    files: &ProjectFiles,
    folder: &str,
    ids: &mut Vec<Id>,
    id_of: fn(Uuid) -> Id,
) {
    ids.retain(|id| files.contains_key(&path(folder, id)));
    let names = files.keys().filter_map(|file| file.strip_prefix(folder)?.strip_prefix('/')?.strip_suffix(".json"));
    for id in names.filter_map(|name| name.parse().ok()).map(id_of) {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
}

fn read(index: Index, files: &ProjectFiles) -> Result<Project, DocError> {
    let mut project = Project::new(index.name);
    project.units = index.units;
    project.numbers = index.numbers;
    project.parts = documents(files, PARTS, &index.parts, plain)?;
    project.assemblies = documents(files, ASSEMBLIES, &index.assemblies, plain)?;
    project.drawings = documents(files, DRAWINGS, &index.drawings, plain)?;
    project.circuits = documents(files, CIRCUITS, &index.circuits, shared)?;
    project.boards = documents(files, BOARDS, &index.boards, shared)?;
    project.symbols = documents(files, SYMBOLS, &index.symbols, shared)?;
    project.footprints = documents(files, FOOTPRINTS, &index.footprints, shared)?;
    project.simulation_models = documents(files, SIMULATION_MODELS, &index.simulation_models, shared)?;
    Ok(project)
}

/// Formulas win over numbers that were changed by hand (A708).
fn checked(mut project: Project) -> Result<Project, DocError> {
    let in_index = |error| corrupt(PROJECT_FILE, error);
    values::name("name", &project.name).map_err(in_index)?;
    numbers::numbers(&project.numbers).and_then(|()| work_out(&mut project.numbers)).map_err(in_index)?;
    let results = Results::of(&project.numbers);
    for part in &mut project.parts {
        let file = path(PARTS, part.id);
        follow(part, &results).and_then(|()| check::part(part)).map_err(|error| corrupt(&file, error))?;
    }
    for assembly in &project.assemblies {
        check::assembly(&project, assembly).map_err(|error| corrupt(&path(ASSEMBLIES, assembly.id), error))?;
    }
    for drawing in &project.drawings {
        check::drawing(&project, drawing).map_err(|error| corrupt(&path(DRAWINGS, drawing.id), error))?;
    }
    Ok(project)
}

fn path(folder: &str, id: impl Display) -> String {
    format!("{folder}/{id}.json")
}

fn pretty(document: &impl Serialize) -> String {
    let mut text = serde_json::to_string_pretty(document).expect("documents have string keys only");
    text.push('\n');
    text
}

fn corrupt(file: &str, reason: impl ToString) -> DocError {
    DocError::CorruptFile { file: file.to_owned(), reason: reason.to_string() }
}

/// Looks at the version alone first, since a newer format may not fit `Index`.
fn read_index(files: &ProjectFiles) -> Result<Index, DocError> {
    #[derive(Deserialize)]
    struct Version {
        schema_version: u32,
    }
    let text = files.get(PROJECT_FILE).ok_or_else(|| corrupt(PROJECT_FILE, "the file is missing"))?;
    let Version { schema_version: found } = serde_json::from_str(text).map_err(|error| corrupt(PROJECT_FILE, error))?;
    if found > SCHEMA_VERSION {
        return Err(DocError::UnsupportedSchemaVersion { found, supported: SCHEMA_VERSION });
    }
    let mut index: Value = serde_json::from_str(text).map_err(|error| corrupt(PROJECT_FILE, error))?;
    if found < 2 {
        // It brought circuits and boards.
        add_lists(&mut index, &["circuits", "boards", "symbols", "footprints"]);
    }
    if found < 3 {
        // It brought simulations.
        add_lists(&mut index, &["simulation_models"]);
    }
    serde_json::from_value(index).map_err(|error| corrupt(PROJECT_FILE, error))
}

/// An older index does not know them.
fn add_lists(index: &mut Value, names: &[&str]) {
    let Some(fields) = index.as_object_mut() else { return };
    fields.extend(names.iter().map(|name| ((*name).to_owned(), Value::Array(Vec::new()))));
}

type Read<T> = fn(&str, &str) -> Result<T, DocError>;

fn shared<T: DocumentFile>(path: &str, text: &str) -> Result<Arc<T>, DocError> {
    electronics::read(path, text).map(Arc::new)
}

fn plain<T: DeserializeOwned>(path: &str, text: &str) -> Result<T, DocError> {
    let value: Value = serde_json::from_str(text).map_err(|error| corrupt(path, error))?;
    require_ids(&value).map_err(|list| corrupt(path, format!("an item in {list} has no id")))?;
    serde_json::from_str(text).map_err(|error| corrupt(path, error))
}

/// Reads the listed documents of one folder, in order.
fn documents<T: Identified>(
    files: &ProjectFiles,
    folder: &str,
    ids: &[T::Id],
    read: Read<T>,
) -> Result<Vec<T>, DocError> {
    let paths: Vec<String> = ids.iter().map(|id| path(folder, id)).collect();
    let mut listed = BTreeSet::new();
    if let Some(repeated) = paths.iter().find(|path| !listed.insert(*path)) {
        return Err(corrupt(PROJECT_FILE, format!("{repeated} is listed twice")));
    }
    let prefix = format!("{folder}/");
    if let Some(stray) = files.keys().find(|file| file.starts_with(&prefix) && !listed.contains(file)) {
        return Err(corrupt(stray, format!("the file is not listed in {PROJECT_FILE}")));
    }
    let read = |(path, id): (&String, &T::Id)| {
        let text = files.get(path).ok_or_else(|| corrupt(path, "the file is missing"))?;
        let document = read(path, text)?;
        if document.id() != *id {
            return Err(corrupt(path, "the id inside does not match the file name"));
        }
        Ok(document)
    };
    paths.iter().zip(ids).map(read).collect()
}

fn require_ids(value: &Value) -> Result<(), &'static str> {
    match value {
        Value::Array(items) => items.iter().try_for_each(require_ids),
        Value::Object(fields) => {
            for list in IDENTIFIED_LISTS {
                let mut items = fields.get(list).and_then(Value::as_array).into_iter().flatten();
                if items.any(|item| item.is_object() && item.get("id").is_none()) {
                    return Err(list);
                }
            }
            fields.values().try_for_each(require_ids)
        }
        _ => Ok(()),
    }
}
