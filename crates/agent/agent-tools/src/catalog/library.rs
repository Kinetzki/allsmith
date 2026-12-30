//! Looking for parts of circuits.

use std::sync::Arc;

use allsmith_doc_model::{CircuitId, Project};
use allsmith_electronics_model::{ComponentModel, Footprint, LibraryRef, Symbol};
use allsmith_part_library::{PartKind, PartSource, Query};
use allsmith_session::{Actor, AddedParts, ErrorCode, ProjectPart, ProjectView, SessionError};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{circuits::shown_name, electronic_parts::the_one};
use crate::{
    AgentTools, ToolOutput,
    changes::to_json,
    errors, pages,
    tool::{Outcome, Tool},
};

const SEARCH_LIBRARY: &str = "\
Finds symbols (for schematics) or footprints (the pads on a board) in the KiCad library that comes with the app, and \
the project's own parts, called `Own:`. All words of `text` have to appear in the name, description or keywords. The best matches come first. `total` counts all \
of them, and `page` 1, 2 and so on shows more.

Example: search_library {kind: \"footprint\", text: \"resistor 0603\"}";

const GET_LIBRARY_ITEM: &str = "\
Shows a symbol or footprint of the library before you use it. A symbol has its `pins` with number, name and electrical \
kind, and often a `footprint` that suits it. A footprint has its `pads` with number, middle and size, in millimetres \
and seen from the front. The pads of a footprint have to carry the pin numbers of the symbol that it is used with. A \
long list goes on with `start` set to the `next_start` of the reply. `shapes` are what the footprint shows in 3D, each \
with its place, and with an `origin` if it is not KiCad's own.

Parts that the project uses are copies. `from: \"project\"` shows such a copy with everything that \
edit_electronic_part has corrected, and takes the name of a second copy, too.

Example: get_library_item {kind: \"symbol\", name: \"Device:R\"}";

const ADD_TO_LIBRARY: &str = "\
Copies a part of the project into the user's own library, so that every project finds it as `Own:` and its name. Do \
this when the user wants to keep the part, because it stays there for all projects. The kinds are:
- component: a component with its value, footprint and simulation model. `name` is its reference. The part is called \
like its value, such as `Own:BAT54`.
- symbol, footprint: a copy that the project uses. `name` as get_circuit and get_board show it. A symbol takes a \
simulation model along when all of its components have the same. With `models_differ` it took none, and you can add \
the components themselves to keep theirs.

With `model_of_old_value` the part went in without a model, because its component got another value after the model. If \
the model fits the new value, too, give it once more with add_simulation_model before you add the part.

`added` names the part, and the footprint that came along because no library has it. A part that is in the user's \
library already is never replaced (FILE_EXISTS), even if yours is newer: only the user can do that, in the app.

Example: add_to_library {kind: \"component\", name: \"D1\"}";

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct AddToLibrary {
    kind: KindInProject,
    name: String,
    /// Of a component. Only needed when several circuits have one with this reference.
    circuit: Option<CircuitId>,
}

#[derive(Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum KindInProject {
    Component,
    Symbol,
    Footprint,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct GetLibraryItem {
    kind: PartKind,
    /// Library and name, as search_library returns it.
    name: String,
    #[serde(default)]
    from: Origin,
    #[serde(default)]
    start: usize,
}

/// Where a symbol or footprint is read.
#[derive(Clone, Copy, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    #[default]
    Library,
    Project,
}

pub fn tools() -> Vec<Tool> {
    vec![
        Tool::reading("search_library", SEARCH_LIBRARY, search_library),
        Tool::reading("get_library_item", GET_LIBRARY_ITEM, get_library_item),
        Tool::app("add_to_library", ADD_TO_LIBRARY, add_to_library).additive(),
    ]
}

fn search_library(view: &ProjectView<'_>, query: Query) -> Outcome {
    to_json(&view.electronic_parts().search(&query).map_err(SessionError::from)?)
}

fn get_library_item(view: &ProjectView<'_>, arguments: GetLibraryItem) -> Outcome {
    let GetLibraryItem { kind, name, from, start } = arguments;
    Ok(match kind {
        PartKind::Symbol => describe_symbol(&*symbol(view, &name, from)?, start),
        PartKind::Footprint => describe_footprint(&*footprint(view, &name, from)?, start),
    })
}

fn add_to_library(tools: &AgentTools, AddToLibrary { kind, name, circuit }: AddToLibrary) -> Outcome<ToolOutput> {
    let session = tools.session();
    let part = match kind {
        KindInProject::Component => component(&session.snapshot().project, circuit, &name)?,
        KindInProject::Symbol => ProjectPart::Symbol { symbol: symbol(&session.view(), &name, Origin::Project)?.id },
        KindInProject::Footprint => {
            ProjectPart::Footprint { footprint: footprint(&session.view(), &name, Origin::Project)?.id }
        }
    };
    let added = session.add_to_library(Actor::Agent, part, false);
    let added = added.map_err(|refused| match refused.code {
        ErrorCode::FileExists => {
            let message = "The user's own library has a part with this name already, and only the user can replace it.";
            errors::error("FILE_EXISTS", message)
        }
        _ => refused.into(),
    })?;
    let AddedParts { names, simulation_model, models_differ, model_of_old_value } = added;
    let value = json!({
        "added": names,
        "simulation_model": simulation_model,
        "models_differ": models_differ,
        "model_of_old_value": model_of_old_value,
    });
    Ok(ToolOutput::Json { value })
}

fn component(project: &Project, circuit: Option<CircuitId>, reference: &str) -> Outcome<ProjectPart> {
    let circuits = project.circuits.iter().filter(|known| circuit.is_none_or(|id| known.id == id));
    let found: Vec<_> = circuits.filter_map(|known| Some((known, known.by_reference(reference)?.id))).collect();
    match found[..] {
        [(circuit, component)] => Ok(ProjectPart::Component { circuit: circuit.id, component }),
        [] => Err(errors::error("NOT_FOUND", format!("no circuit has a component {reference}"))),
        _ => {
            let circuits = found.iter().map(|(circuit, _)| format!("{} ({})", circuit.name, circuit.id));
            let circuits = circuits.collect::<Vec<_>>().join(", ");
            Err(errors::invalid(format!("several circuits have a component {reference}. Name one of them: {circuits}")))
        }
    }
}

pub fn symbol(view: &ProjectView<'_>, name: &str, from: Origin) -> Outcome<Arc<Symbol>> {
    match from {
        Origin::Library => {
            let symbol = view.electronic_parts().symbol(&library_name(name)?).map_err(SessionError::from)?;
            Ok(Arc::new(symbol))
        }
        Origin::Project => {
            let project = &view.snapshot().project;
            the_one(&project.symbols, name, |symbol| (symbol.source.as_ref(), &symbol.name)).map(Arc::clone)
        }
    }
}

pub fn footprint(view: &ProjectView<'_>, name: &str, from: Origin) -> Outcome<Arc<Footprint>> {
    match from {
        Origin::Library => {
            let footprint = view.electronic_parts().footprint(&library_name(name)?).map_err(SessionError::from)?;
            Ok(Arc::new(footprint))
        }
        Origin::Project => {
            let project = &view.snapshot().project;
            the_one(&project.footprints, name, |found| (found.source.as_ref(), &found.name)).map(Arc::clone)
        }
    }
}

pub fn library_name(name: &str) -> Outcome<LibraryRef> {
    name.parse().map_err(|error| errors::invalid(format!("name: {error}")))
}

fn describe_symbol(symbol: &Symbol, start: usize) -> Value {
    let pins = symbol.units.iter().zip(1..).flat_map(|(unit, number)| {
        let pins = unit.pins.iter();
        pins.map(move |pin| json!({ "number": pin.number, "name": pin.name, "kind": pin.kind, "unit": number }))
    });
    let mut reply = json!({
        "name": shown_name(symbol.source.as_ref(), &symbol.name),
        "description": symbol.description,
        "kind": symbol.kind,
        "prefix": symbol.prefix,
        "value": symbol.value,
        "footprint": symbol.footprint,
        "units": symbol.units.len(),
    });
    pages::add(&mut reply, "pins", pins.collect(), start);
    reply
}

fn describe_shape(shape: &ComponentModel) -> Value {
    let mut shown = json!(shape.place());
    shown["file"] = json!(shape.file);
    if let Some(origin) = &shape.origin {
        shown["origin"] = json!(origin);
    }
    shown
}

fn describe_footprint(footprint: &Footprint, start: usize) -> Value {
    let mut reply = json!({
        "name": shown_name(footprint.source.as_ref(), &footprint.name),
        "description": footprint.description,
        "mount": footprint.mount,
        "height": footprint.height,
        "shapes": footprint.models.iter().map(describe_shape).collect::<Vec<_>>(),
    });
    let pads = footprint.pads.iter().map(|pad| {
        let mut shown = json!({ "number": pad.number, "at": pad.at, "size": pad.shape.size(), "angle": pad.angle });
        if let Some(hole) = pad.hole {
            shown["hole"] = json!(hole);
        }
        shown
    });
    pages::add(&mut reply, "pads", pads.collect(), start);
    reply
}
