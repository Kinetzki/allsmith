//! The models that the parts of a file use, each of them once, and the files that they are from.

use std::collections::BTreeMap;

use allsmith_electronics_model::{Behavior, SimulationModel, SimulationModelId, check};
use allsmith_model_reader::{ModelFile, Refused};

use super::{ModelFiles, ModelPlace};

/// Of files and models together, in bytes. Every part of a small schematic could ask for the same large model with
/// another number in it.
const MAX_BYTES: usize = 100_000_000;

pub struct Shelf<'f> {
    files: ModelFiles<'f>,
    /// By their paths, with what is in them or why they cannot be used.
    known: BTreeMap<String, Result<ModelFile, String>>,
    models: Vec<SimulationModel>,
    left: usize,
}

impl<'f> Shelf<'f> {
    pub fn new(files: ModelFiles<'f>) -> Self {
        Self { files, known: BTreeMap::new(), models: Vec::new(), left: MAX_BYTES }
    }

    /// What is in a file that a field names. The reason why not begins with its name.
    pub fn file(&mut self, path: &str) -> Result<&ModelFile, String> {
        if !self.known.contains_key(path) {
            let file = self.read(path).map_err(|reason| format!("{}: {reason}", file_name(path)));
            self.known.insert(path.to_owned(), file);
        }
        self.known[path].as_ref().map_err(Clone::clone)
    }

    fn read(&mut self, path: &str) -> Result<ModelFile, String> {
        let bytes = (self.files)(place(path)?)?;
        self.take(bytes.len())?;
        allsmith_model_reader::read(&bytes).map_err(|refused| reason(&refused))
    }

    fn take(&mut self, bytes: usize) -> Result<(), String> {
        let left = self.left.checked_sub(bytes);
        self.left = left.ok_or_else(|| format!("all models together are larger than {} MB", MAX_BYTES / 1_000_000))?;
        Ok(())
    }

    /// A new model, unless another part has the same.
    pub fn put(&mut self, name: &str, behavior: Behavior) -> Result<&SimulationModel, String> {
        let known = self.models.iter().position(|model| model.name == name && model.behavior == behavior);
        let index = known.unwrap_or(self.models.len());
        if known.is_none() {
            let lines = behavior.text().map_or(&[][..], |text| &text.lines);
            self.take(lines.iter().map(String::len).sum())?;
            let model = SimulationModel { id: SimulationModelId::new(), name: name.to_owned(), behavior };
            check::simulation_model(&model).map_err(|reason| reason.to_string())?;
            self.models.push(model);
        }
        Ok(&self.models[index])
    }

    pub fn into_models(self) -> Vec<SimulationModel> {
        self.models
    }
}

/// What the file is called, without the folders on the way to it.
pub fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// Whether KiCad brings the file along.
pub fn is_of_kicad(path: &str) -> bool {
    matches!(place(path), Ok(ModelPlace::KicadSymbols(_)))
}

fn place(path: &str) -> Result<ModelPlace<'_>, String> {
    if path.starts_with("kicad-embed:") {
        return Err("files inside of a schematic are not read".to_owned());
    }
    let in_brackets = |open: &str, close: char| path.strip_prefix(open)?.split_once(close);
    let Some((folder, inside)) = in_brackets("${", '}').or_else(|| in_brackets("$(", ')')) else {
        return Ok(ModelPlace::Project(path));
    };
    let inside = inside.trim_start_matches(['/', '\\']);
    // Each version of KiCad has a name of its own for the folder of its symbols, such as `KICAD10_SYMBOL_DIR`.
    let version = folder.strip_prefix("KICAD").and_then(|folder| folder.strip_suffix("_SYMBOL_DIR"));
    match folder {
        "KIPRJMOD" => Ok(ModelPlace::Project(inside)),
        _ if version.is_some_and(|version| version.chars().all(|sign| sign.is_ascii_digit())) => {
            Ok(ModelPlace::KicadSymbols(inside))
        }
        _ => Err(format!("it is not known which folder `{folder}` is")),
    }
}

/// Without the name of the model, which whoever reads it knows.
pub fn reason(refused: &Refused) -> String {
    let Refused { statement, reason, .. } = refused;
    if statement.is_empty() { reason.clone() } else { format!("`{statement}`: {reason}") }
}
