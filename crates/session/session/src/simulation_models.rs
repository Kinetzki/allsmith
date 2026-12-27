//! Gives components models that say how they behave in a simulation (D74).

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::Arc,
};

use allsmith_doc_model::{CircuitId, Command, ComponentId, Project, SimulationModelId, name_from};
use allsmith_electronics_model::{
    Behavior, Circuit, CircuitEdit, Component, ComponentSimulation, DataSheet, ModelCopy, ModelOrigin, ModelText,
    PinPairs, Quantity, SimulationModel, Symbol, pin_pairs,
};
use allsmith_model_reader::{LeftOut, Model, ModelFile, Refused, read, read_again};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use ts_rs::TS;

use crate::{
    Actor, ChangeOutcome, ErrorCode, Session, SessionError, error_mapping::while_importing, exchange::scope,
    labels::ADD_SIMULATION_MODEL, model::not_found, session::logged,
};

/// Of the models in a file, in an error.
const MOST_NAMED: usize = 50;

#[derive(Debug, Clone)]
pub struct ModelRequest {
    pub actor: Actor,
    /// The revision the caller last read. Required for agents.
    pub base_revision: Option<u64>,
    pub circuit: CircuitId,
    pub components: Vec<ComponentId>,
    /// Also to all others that have the symbol and the value of one of them (A321).
    pub and_alike: bool,
    pub source: ModelSource,
    /// One for each copy of the model. None when the names of the pins are to say it (A320).
    pub pins: Option<Vec<StatedPins>>,
}

/// Every pin of a model, with the number of the component's pin that it is. None for one that stays open.
pub type StatedPins = BTreeMap<String, Option<String>>;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export, export_to = "simulation/")]
pub enum ModelSource {
    /// One that the project has already.
    Project { model: SimulationModelId },
    File {
        path: PathBuf,
        /// Which model of the file. Needed when it is not clear.
        #[serde(default)]
        entry: Option<String>,
        /// Numbers that the model needs, or takes instead of its own (A352).
        #[serde(default)]
        values: BTreeMap<String, Quantity>,
    },
    /// In the simulator's language, like the contents of a file.
    Text {
        text: String,
        #[serde(default)]
        entry: Option<String>,
        #[serde(default)]
        values: BTreeMap<String, Quantity>,
    },
    DataSheet {
        /// The value of the first component when left out.
        #[serde(default)]
        name: Option<String>,
        values: DataSheet,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "simulation/")]
pub struct GivenModel {
    pub outcome: ChangeOutcome,
    pub model: SimulationModelId,
    /// All that have it now because of this.
    pub components: Vec<ComponentId>,
    /// Statements of the file that only matter to whoever simulates it alone (A319).
    pub left_out: Vec<LeftOutStatement>,
    /// Other models of the file that cannot be used.
    pub refused: Vec<RefusedModel>,
}

/// What somebody can choose from.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "simulation/")]
pub struct ModelsInFile {
    pub models: Vec<ModelInFile>,
    pub refused: Vec<RefusedModel>,
    pub left_out: Vec<LeftOutStatement>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "simulation/")]
pub struct ModelInFile {
    pub name: String,
    pub pins: Vec<String>,
    /// Values that have to be given with it (A352).
    pub needs: Vec<String>,
    /// Values that can be changed, each with what the file says.
    pub presets: BTreeMap<String, String>,
    /// It is a piece of another model, so hardly anybody wants it by itself.
    pub is_used_by_others: bool,
    /// Comments of the file next to it. They often say which pin is which, and are only there to be read.
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "simulation/")]
pub struct RefusedModel {
    /// None when it is about the whole file.
    pub model: Option<String>,
    pub line: Option<usize>,
    pub statement: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "simulation/")]
pub struct LeftOutStatement {
    pub line: usize,
    pub statement: String,
}

/// What somebody has to say before a component can have a model.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "simulation/")]
pub struct UnmatchedPins {
    pub model: String,
    pub model_pins: Vec<String>,
    /// The reference of the first one whose pins do not match.
    pub component: String,
    pub component_pins: Vec<NamedPin>,
    /// The pairs that are clear, for each copy of the model.
    pub clear: Vec<ModelCopy>,
    /// What the file says next to the model. Empty for one that the project has already.
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "simulation/")]
pub struct NamedPin {
    pub number: String,
    pub name: String,
}

impl Session {
    /// The model gets into the project first, unless that has the same already. A data sheet model that nobody uses
    /// any longer goes. All of it is one undo step.
    pub fn give_simulation_model(&self, request: ModelRequest) -> Result<GivenModel, SessionError> {
        let ModelRequest { actor, base_revision, circuit, components, and_alike, source, pins } = request;
        logged(actor, "give a simulation model", || {
            let mut writer = self.begin(actor, base_revision)?;
            let project = Arc::clone(&writer.model.project);
            let circuit = project.circuits.iter().find(|known| known.id == circuit);
            let circuit = circuit.ok_or_else(|| not_found("circuit", request.circuit))?;
            let receivers = receivers(circuit, &components, and_alike)?;
            let found = self.found(&project, actor, source, receivers[0])?;
            let edits = edits(&project, &found, &receivers, pins.as_deref())?;
            let Found { model, is_new, left_out, refused, .. } = found;
            let mut commands = Vec::new();
            if is_new {
                commands.push(Command::AddSimulationModel { simulation_model: Arc::clone(&model) });
            }
            commands.push(Command::EditCircuit { circuit: circuit.id, edits });
            let replaced = replaced(&project, &model, &receivers);
            commands.extend(replaced.map(|simulation_model| Command::DeleteSimulationModel { simulation_model }));
            let label = if is_new { ADD_SIMULATION_MODEL } else { "Set simulation model" };
            let outcome = self.change(&mut writer, actor, &commands, Some(label.to_owned()))?;
            let components = receivers.iter().map(|component| component.id).collect();
            Ok(GivenModel { outcome, model: model.id, components, left_out, refused })
        })
    }

    /// Changes nothing.
    pub fn models_in_file(&self, actor: Actor, path: &Path) -> Result<ModelsInFile, SessionError> {
        self.admission().check(actor)?;
        let ModelFile { models, refused, left_out } = self.model_file(actor, path)?;
        let model = |Model { name, pins, needs, presets, is_used_by_others, notes, .. }: Model| ModelInFile {
            name,
            pins,
            needs,
            presets,
            is_used_by_others,
            notes,
        };
        Ok(ModelsInFile {
            models: models.into_iter().map(model).collect(),
            refused: refused.into_iter().map(Into::into).collect(),
            left_out: left_out.into_iter().map(Into::into).collect(),
        })
    }

    fn model_file(&self, actor: Actor, path: &Path) -> Result<ModelFile, SessionError> {
        let bytes = self.repository.read_external(path, scope(actor)).map_err(while_importing)?;
        read(&bytes).map_err(refused_by_reader)
    }

    fn found(
        &self,
        project: &Project,
        actor: Actor,
        source: ModelSource,
        first: &Component,
    ) -> Result<Found, SessionError> {
        let from_text = |file: ModelFile, entry: Option<String>, values, name: Option<String>| {
            let Chosen { model, left_out, refused } = chosen(file, entry.as_deref())?;
            let values = values_for(&model, values)?;
            let Model { name: entry, pins, lines, notes, .. } = model;
            let name_of_model = entry.clone();
            let behavior = Behavior::File(ModelText { file: name, entry, pins, values, lines });
            Ok(Found { left_out, refused, notes, ..Found::new(project, &name_of_model, behavior) })
        };
        match source {
            ModelSource::Project { model: id } => {
                let model = project.simulation_models.iter().find(|model| model.id == id);
                Ok(Found::known(Arc::clone(model.ok_or_else(|| not_found("simulation model", id))?)))
            }
            ModelSource::File { path, entry, values } => {
                let file = self.model_file(actor, &path)?;
                let name = path.file_name().and_then(|name| name_from(&name.to_string_lossy()));
                from_text(file, entry, values, name)
            }
            ModelSource::Text { text, entry, values } => {
                from_text(read(text.as_bytes()).map_err(refused_by_reader)?, entry, values, None)
            }
            ModelSource::DataSheet { name, values } => {
                let name = name.or_else(|| name_from(&first.value)).unwrap_or_else(|| first.reference.clone());
                Ok(Found::new(project, &name, Behavior::DataSheet(values)))
            }
        }
    }
}

struct Found {
    model: Arc<SimulationModel>,
    is_new: bool,
    left_out: Vec<LeftOutStatement>,
    refused: Vec<RefusedModel>,
    notes: Vec<String>,
}

impl Found {
    fn known(model: Arc<SimulationModel>) -> Self {
        Self { model, is_new: false, left_out: Vec::new(), refused: Vec::new(), notes: Vec::new() }
    }

    /// The project's own, when it has one that behaves the same.
    fn new(project: &Project, name: &str, behavior: Behavior) -> Self {
        if let Some(known) = project.simulation_models.iter().find(|model| model.behavior == behavior) {
            return Self::known(Arc::clone(known));
        }
        let model = SimulationModel { id: SimulationModelId::new(), name: name.to_owned(), behavior };
        Self { is_new: true, ..Self::known(Arc::new(model)) }
    }
}

struct Chosen {
    model: Model,
    left_out: Vec<LeftOutStatement>,
    refused: Vec<RefusedModel>,
}

/// Without a name it is the only one that is not a piece of another.
fn chosen(file: ModelFile, entry: Option<&str>) -> Result<Chosen, SessionError> {
    let ModelFile { mut models, refused, left_out } = file;
    let is_it = |name: &str| entry.is_some_and(|entry| name.eq_ignore_ascii_case(entry));
    let places: Vec<usize> = match entry {
        Some(_) => models.iter().position(|model| is_it(&model.name)).into_iter().collect(),
        None => (0..models.len()).filter(|place| !models[*place].is_used_by_others).collect(),
    };
    let [place] = places[..] else {
        let refusal = match entry {
            Some(_) => refused.into_iter().find(|refusal| refusal.model.as_deref().is_some_and(is_it)),
            None => refused.into_iter().next().filter(|_| places.is_empty()),
        };
        let names: Vec<&str> = models.iter().take(MOST_NAMED).map(|model| &*model.name).collect();
        return Err(match (refusal, entry) {
            (Some(refusal), _) => refused_by_reader(refusal),
            (None, Some(entry)) => {
                let known = if names.is_empty() { String::new() } else { format!("; it has {}", names.join(", ")) };
                let message = format!("there is no simulation model {entry} in it{known}");
                SessionError::new(ErrorCode::NotFound, message).with_details(json!({ "models": names }))
            }
            (None, None) => {
                let message = format!("say which model it is to be: {}", names.join(", "));
                SessionError::new(ErrorCode::InvalidArgs, message)
                    .with_details(json!({ "field": "entry", "models": names }))
            }
        });
    };
    Ok(Chosen {
        model: models.swap_remove(place),
        left_out: left_out.into_iter().map(Into::into).collect(),
        refused: refused.into_iter().map(Into::into).collect(),
    })
}

/// With the names as the model writes them (A352).
fn values_for(model: &Model, given: BTreeMap<String, Quantity>) -> Result<BTreeMap<String, Quantity>, SessionError> {
    let known = || model.needs.iter().chain(model.presets.keys());
    let mut values = BTreeMap::new();
    for (name, value) in given {
        let Some(known) = known().find(|known| known.eq_ignore_ascii_case(&name)) else {
            let known: Vec<&String> = known().collect();
            let message = format!("{} knows no value {name}", model.name);
            return Err(SessionError::new(ErrorCode::InvalidArgs, message)
                .with_details(json!({ "field": format!("values.{name}"), "known": known })));
        };
        values.insert(known.clone(), value);
    }
    let missing: Vec<&str> =
        model.needs.iter().filter(|need| !values.contains_key(*need)).map(|need| &**need).collect();
    if missing.is_empty() {
        return Ok(values);
    }
    let message = format!("{} needs a number for {}, which its text does not have", model.name, missing.join(", "));
    Err(SessionError::new(ErrorCode::ModelRefused, message)
        .with_details(json!({ "model": model.name, "needs": missing })))
}

fn receivers<'a>(
    circuit: &'a Circuit,
    chosen: &[ComponentId],
    and_alike: bool,
) -> Result<Vec<&'a Arc<Component>>, SessionError> {
    if chosen.is_empty() {
        let message = "say which components are to have the model";
        return Err(SessionError::new(ErrorCode::InvalidArgs, message).with_details(json!({ "field": "components" })));
    }
    let find = |id: &ComponentId| {
        let component = circuit.components.iter().find(|component| component.id == *id);
        component.ok_or_else(|| not_found("component", *id))
    };
    let mut receivers = chosen.iter().map(find).collect::<Result<Vec<_>, _>>()?;
    if and_alike {
        let kind = |component: &Component| (component.symbol, component.value.trim().to_owned());
        let kinds: BTreeSet<_> = receivers.iter().map(|component| kind(component)).collect();
        receivers.extend(circuit.components.iter().filter(|component| kinds.contains(&kind(component))));
    }
    let mut known = BTreeSet::new();
    receivers.retain(|component| known.insert(component.id));
    Ok(receivers)
}

/// One for all components whose pins belong to the model in the same way.
fn edits(
    project: &Project,
    Found { model, notes, .. }: &Found,
    receivers: &[&Arc<Component>],
    stated: Option<&[StatedPins]>,
) -> Result<Vec<CircuitEdit>, SessionError> {
    let stated = stated.map(|stated| as_stated(model, stated)).transpose()?;
    let mut groups: Vec<(Vec<ModelCopy>, Vec<ComponentId>)> = Vec::new();
    for component in receivers {
        let copies = match &stated {
            Some(copies) => copies.clone(),
            None => {
                let symbol = project.symbols.iter().find(|symbol| symbol.id == component.symbol);
                let symbol = symbol.ok_or_else(|| not_found("symbol", component.symbol))?;
                match pin_pairs(model, symbol) {
                    PinPairs { copies, are_complete: true } => copies,
                    PinPairs { copies, are_complete: false } => {
                        return Err(unmatched(model, notes, component, symbol, copies));
                    }
                }
            }
        };
        match groups.iter_mut().find(|(known, _)| *known == copies) {
            Some((_, components)) => components.push(component.id),
            None => groups.push((copies, vec![component.id])),
        }
    }
    let edit = |(copies, components)| {
        let simulation = Some(ComponentSimulation::Model { model: model.id, copies });
        CircuitEdit::SetSimulation { components, simulation }
    };
    Ok(groups.into_iter().map(edit).collect())
}

/// Nothing is left to a guess: each pin has to be named, also one that stays open.
fn as_stated(model: &SimulationModel, stated: &[StatedPins]) -> Result<Vec<ModelCopy>, SessionError> {
    let pins = model.pins();
    let refused = |reason: String| {
        let details = json!({ "field": "pins", "model_pins": pins });
        SessionError::new(ErrorCode::InvalidArgs, reason).with_details(details)
    };
    let copy = |stated: &StatedPins| {
        let is_same = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase();
        if let Some(unknown) = stated.keys().find(|name| !pins.iter().any(|pin| is_same(pin, name))) {
            return Err(refused(format!("the model has no pin {unknown}")));
        }
        let mut copy = ModelCopy::new();
        for pin in &pins {
            let mut found = stated.iter().filter(|(name, _)| is_same(pin, name)).map(|(_, number)| number);
            let (Some(number), None) = (found.next(), found.next()) else {
                return Err(refused(format!(
                    "say once which pin of the component is {pin} of the model, or null if it stays open"
                )));
            };
            if let Some(number) = number {
                copy.insert((*pin).to_owned(), number.clone());
            }
        }
        Ok(copy)
    };
    stated.iter().map(copy).collect()
}

fn unmatched(
    model: &SimulationModel,
    notes: &[String],
    component: &Component,
    symbol: &Symbol,
    clear: Vec<ModelCopy>,
) -> SessionError {
    // The units of a symbol can share a pin.
    let mut known = BTreeSet::new();
    let pins = symbol.pins().filter(|pin| known.insert(&pin.number));
    let details = UnmatchedPins {
        model: model.name.clone(),
        model_pins: model.pins().into_iter().map(str::to_owned).collect(),
        component: component.reference.clone(),
        component_pins: pins.map(|pin| NamedPin { number: pin.number.clone(), name: pin.name.clone() }).collect(),
        clear,
        notes: notes.to_vec(),
    };
    let message =
        format!("nobody can tell which pin of {} is which pin of the model {}", component.reference, model.name);
    SessionError::new(ErrorCode::PinsUnmatched, message).with_details(json!(details))
}

/// Data sheet models that only these components had. One from a file stays, because nobody can type it again.
fn replaced(
    project: &Project,
    model: &SimulationModel,
    receivers: &[&Arc<Component>],
) -> impl Iterator<Item = SimulationModelId> {
    let receiving: BTreeSet<ComponentId> = receivers.iter().map(|component| component.id).collect();
    let others = project.circuits.iter().flat_map(|circuit| &circuit.components);
    let others = others.filter(|component| !receiving.contains(&component.id));
    let used: BTreeSet<_> = others.filter_map(|component| component.simulation_model()).chain([model.id]).collect();
    let before: BTreeSet<_> = receivers.iter().filter_map(|component| component.simulation_model()).collect();
    let is_typed = |id: &SimulationModelId| {
        let model = project.simulation_models.iter().find(|model| model.id == *id);
        model.is_some_and(|model| model.behavior.origin() == ModelOrigin::DataSheet)
    };
    before.into_iter().filter(move |id| !used.contains(id)).filter(is_typed).collect::<Vec<_>>().into_iter()
}

/// However a model gets into a project, its text has to be one that the reader has put together.
pub fn check_new_model(command: &Command) -> Result<(), SessionError> {
    let Command::AddSimulationModel { simulation_model: model } = command else { return Ok(()) };
    let Some(text) = model.behavior.text() else { return Ok(()) };
    let known = read_again(&text.entry, &text.lines).map_err(refused_by_reader)?;
    let is_missing = |need: &&String| !text.values.keys().any(|name| name.eq_ignore_ascii_case(need));
    let missing: Vec<&String> = known.needs.iter().filter(is_missing).collect();
    if known.lines == text.lines && known.pins == text.pins && missing.is_empty() {
        return Ok(());
    }
    let message = format!("the text of the simulation model {} is not as allsmith writes it", model.name);
    Err(SessionError::new(ErrorCode::ModelRefused, message)
        .with_details(json!({ "model": model.name, "needs": missing })))
}

fn refused_by_reader(refusal: Refused) -> SessionError {
    let RefusedModel { model, line, statement, reason } = refusal.into();
    let message = match &model {
        Some(model) => format!("the simulation model {model} cannot be used: {reason}"),
        None => format!("this text cannot be used for simulations: {reason}"),
    };
    let details = json!({ "model": model, "line": line, "statement": statement });
    SessionError::new(ErrorCode::ModelRefused, message).with_details(details)
}

impl From<Refused> for RefusedModel {
    fn from(Refused { model, line, statement, reason }: Refused) -> Self {
        Self { model, line, statement, reason }
    }
}

impl From<LeftOut> for LeftOutStatement {
    fn from(LeftOut { line, statement }: LeftOut) -> Self {
        Self { line, statement }
    }
}
