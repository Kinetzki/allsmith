//! Converts a project to and from its JSON files: `project.json` plus one file per document.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Display,
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use uuid::Uuid;

use crate::{
    AssemblyId, DisplayUnits, DocError, DrawingId, PartId, Project, SCHEMA_VERSION,
    lookup::Identified,
    validate::{project as check, values},
};

/// Relative path with forward slashes to file content.
pub type ProjectFiles = BTreeMap<String, String>;

const PROJECT_FILE: &str = "project.json";
const PARTS: &str = "parts";
const ASSEMBLIES: &str = "assemblies";
const DRAWINGS: &str = "drawings";

/// Lists whose items must carry an id in a file. Commands may leave ids out, files may not,
/// because a generated one would differ on every load.
const IDENTIFIED_LISTS: [&str; 7] =
    ["features", "entities", "constraints", "instances", "joints", "views", "dimensions"];

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Index {
    schema_version: u32,
    name: String,
    units: DisplayUnits,
    parts: Vec<PartId>,
    assemblies: Vec<AssemblyId>,
    drawings: Vec<DrawingId>,
}

/// The output is stable: equal projects always give identical text.
pub fn to_files(project: &Project) -> ProjectFiles {
    let index = Index {
        schema_version: SCHEMA_VERSION,
        name: project.name.clone(),
        units: project.units,
        parts: project.parts.iter().map(|part| part.id).collect(),
        assemblies: project.assemblies.iter().map(|assembly| assembly.id).collect(),
        drawings: project.drawings.iter().map(|drawing| drawing.id).collect(),
    };
    let mut files = ProjectFiles::from([(PROJECT_FILE.to_owned(), pretty(&index))]);
    files.extend(project.parts.iter().map(|part| (path(PARTS, part.id), pretty(part))));
    files.extend(project.assemblies.iter().map(|assembly| (path(ASSEMBLIES, assembly.id), pretty(assembly))));
    files.extend(project.drawings.iter().map(|drawing| (path(DRAWINGS, drawing.id), pretty(drawing))));
    files
}

/// Older format versions are upgraded.
pub fn from_files(files: &ProjectFiles) -> Result<Project, DocError> {
    read(read_index(files)?, files)
}

/// Like `from_files`, for files from two versions of a project. The documents that are there count, whatever
/// `project.json` lists: those that it lists come first, in its order.
pub fn from_mixed_files(files: &ProjectFiles) -> Result<Project, DocError> {
    let mut index = read_index(files)?;
    relist(files, PARTS, &mut index.parts, PartId);
    relist(files, ASSEMBLIES, &mut index.assemblies, AssemblyId);
    relist(files, DRAWINGS, &mut index.drawings, DrawingId);
    read(index, files)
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
    project.parts = documents(files, PARTS, &index.parts)?;
    project.assemblies = documents(files, ASSEMBLIES, &index.assemblies)?;
    project.drawings = documents(files, DRAWINGS, &index.drawings)?;

    values::name("name", &project.name).map_err(|error| corrupt(PROJECT_FILE, error))?;
    for part in &project.parts {
        check::part(part).map_err(|error| corrupt(&path(PARTS, part.id), error))?;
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
    serde_json::from_str(text).map_err(|error| corrupt(PROJECT_FILE, error))
}

/// Reads the listed documents of one folder, in order.
fn documents<T>(files: &ProjectFiles, folder: &str, ids: &[T::Id]) -> Result<Vec<T>, DocError>
where
    T: Identified + DeserializeOwned,
{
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
        let value: Value = serde_json::from_str(text).map_err(|error| corrupt(path, error))?;
        require_ids(&value).map_err(|list| corrupt(path, format!("an item in {list} has no id")))?;
        let document: T = serde_json::from_str(text).map_err(|error| corrupt(path, error))?;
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
