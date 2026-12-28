//! The window of the app: what the user sees there, and what an agent wants to show them.

mod place;

use allsmith_doc_model::{AssemblyId, BoardId, CircuitId, DrawingId, FeatureId, Member, PageId, PartId};
use allsmith_electronics_model::Point;
use allsmith_electronics_state::{BoardItem, PageItem};
use allsmith_session::{ChangedItem, ProjectView};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::library::{self, Origin};
use crate::{
    AgentTools, BoardLook, ToShow, ToolError, ToolOutput, Window, WindowError, WindowState, errors, pages,
    tool::{Outcome, Tool},
};

const SHOW_IN_APP: &str = "\
Shows the user something in the app: opens a document in the active pane, selects what you name in it and brings it into \
view. Use it when you talk with the user about something they should look at. No document changes, and the window does \
not come to the front.

While the user is in the middle of something, such as a sketch, a form or a question, nothing happens and you get \
USER_BUSY. Then say in words what you mean instead of trying again at once.

- part: `feature` selects one of its steps.
- circuit, board: `items` takes references such as `R1`, and `item` names of get_circuit, get_board and get_problems. In \
a circuit they have to be on one page. `at` turns to a place in millimetres instead.
- board: `view: \"3d\"` shows it in 3D, where `items` takes only components and there is no `at`.
- symbol, footprint: the project's own copy, named as get_circuit and get_board show it.
- assembly, drawing: only opened.

Examples: show_in_app {document: {type: \"board\", id: \"<uuid>\", items: [\"R1\"]}}
show_in_app {document: {type: \"board\", id: \"<uuid>\", view: \"3d\"}}
show_in_app {document: {type: \"circuit\", id: \"<uuid>\", items: [\"R1\", \"R2\"]}}
show_in_app {document: {type: \"part\", id: \"<uuid>\"}}";

const RENDER_APP: &str = "\
Returns a PNG picture of the app's window as the user has it, with its lists, forms and messages. Use it to see what the \
user talks about. For the documents themselves, render_view and render_sheet show more and need no window. There is no \
picture while the settings are open or the window is minimized.";

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ShowInApp {
    document: Document,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum Document {
    Part {
        id: PartId,
        feature: Option<FeatureId>,
    },
    Assembly {
        id: AssemblyId,
    },
    Drawing {
        id: DrawingId,
    },
    Circuit {
        id: CircuitId,
        /// The one with the items when left out, or whichever is open.
        page: Option<PageId>,
        #[serde(default)]
        items: Vec<String>,
        at: Option<Point>,
    },
    Board {
        id: BoardId,
        /// 2d when left out.
        #[serde(default)]
        view: BoardLook,
        #[serde(default)]
        items: Vec<String>,
        at: Option<Point>,
    },
    Symbol {
        name: String,
    },
    Footprint {
        name: String,
    },
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct RenderApp {}

pub fn tools() -> Vec<Tool> {
    vec![
        Tool::app("show_in_app", SHOW_IN_APP, show_in_app).additive(),
        Tool::app("render_app", RENDER_APP, render_app).read_only(),
    ]
}

fn show_in_app(tools: &AgentTools, ShowInApp { document }: ShowInApp) -> Outcome<ToolOutput> {
    let window = window(tools)?;
    window.show(to_show(&tools.session().view(), document)?)?;
    Ok(ToolOutput::Json { value: json!({ "shown": true }) })
}

fn render_app(tools: &AgentTools, _: RenderApp) -> Outcome<ToolOutput> {
    Ok(ToolOutput::Image { png_base64: window(tools)?.picture()? })
}

fn window(tools: &AgentTools) -> Outcome<&dyn Window> {
    let missing = || {
        errors::error(
            "NOT_IN_APP",
            "The user does not have this project open in allsmith, so there is no window. All other tools still work.",
        )
    };
    tools.host()?.window().ok_or_else(missing)
}

impl From<WindowError> for ToolError {
    fn from(refusal: WindowError) -> Self {
        match refusal {
            WindowError::Busy(with) => {
                let message = format!(
                    "The user is busy with {with}, so nothing was shown. Say in words what you mean, or ask them to \
                     finish first."
                );
                Self { details: json!({ "busy_with": with }), ..errors::error("USER_BUSY", message) }
            }
            WindowError::Silent => {
                errors::error("WINDOW_SILENT", "The window did not answer in time. All other tools still work.")
            }
            WindowError::Gone => errors::error("NOT_FOUND", "The window no longer has this document."),
            WindowError::SettingsOpen => errors::error(
                "NOT_ALLOWED",
                "The user has the settings open, and pictures of them are not taken. Ask the user to close them.",
            ),
            WindowError::Minimized => {
                errors::error("RENDER_UNAVAILABLE", "The window is minimized. Ask the user to bring it back.")
            }
            WindowError::NoPicture(cause) => {
                tracing::error!(%cause, "the window could not be pictured");
                errors::error("RENDER_UNAVAILABLE", "There is no picture of the window right now.")
            }
        }
    }
}

fn to_show(project: &ProjectView<'_>, document: Document) -> Outcome<ToShow> {
    let snapshot = project.snapshot();
    let there = |is_there: bool, what: &str| {
        is_there.then_some(()).ok_or_else(|| errors::error("NOT_FOUND", format!("the project has no such {what}")))
    };
    let opened = |document| ToShow {
        revision: snapshot.revision,
        document,
        page: None,
        view: None,
        feature: None,
        items: Vec::new(),
        layer: None,
        place: None,
    };
    Ok(match document {
        Document::Part { id, feature } => {
            let part = snapshot.project.part(id);
            there(part.is_some(), "part")?;
            let has = |feature| part.is_some_and(|part| part.features.iter().any(|step| step.id == feature));
            there(feature.is_none_or(has), "step in this part")?;
            ToShow { feature, ..opened(ChangedItem::Part(id)) }
        }
        Document::Assembly { id } => {
            there(snapshot.project.assembly(id).is_some(), "assembly")?;
            opened(ChangedItem::Assembly(id))
        }
        Document::Drawing { id } => {
            there(snapshot.project.drawing(id).is_some(), "drawing")?;
            opened(ChangedItem::Drawing(id))
        }
        Document::Circuit { id, page, items, at } => {
            let found = place::on_circuit(project, id, page, &items, at)?;
            let (page, items, place) = (found.page, found.items, found.place);
            ToShow { page, items, place, ..opened(ChangedItem::Circuit(id)) }
        }
        Document::Board { id, view, items, at } => {
            let place::OnBoard { items, layer, place } = match view {
                BoardLook::Flat => place::on_board(project, id, &items, at)?,
                BoardLook::InSpace => place::in_space(project, id, &items, at)?,
            };
            ToShow { view: Some(view), items, layer, place, ..opened(ChangedItem::Board(id)) }
        }
        Document::Symbol { name } => opened(ChangedItem::Symbol(library::symbol(project, &name, Origin::Project)?.id)),
        Document::Footprint { name } => {
            opened(ChangedItem::Footprint(library::footprint(project, &name, Origin::Project)?.id))
        }
    })
}

/// What the user sees, in the words of the other tools.
pub fn describe(project: &ProjectView<'_>, state: &WindowState) -> Outcome {
    let WindowState { panes, selected, busy_with, settings_open } = state;
    let open = panes.first().and_then(|pane| pane.document);
    let items: Vec<Value> = selected.items.iter().map(|item| named(item, reference(project, open, item))).collect();
    let component = selected.component.as_ref().map(|component| {
        let board = match (open, project.snapshot()) {
            (Some(ChangedItem::Assembly(id)), snapshot) => snapshot.project.assembly(id).and_then(|assembly| {
                let instance = assembly.instances.iter().find(|instance| instance.id == component.instance)?;
                Some(instance.member)
            }),
            _ => None,
        };
        let reference = match board {
            Some(Member::Board(board)) => on_board(project, board, &component.item),
            _ => None,
        };
        let mut shown = named(&component.item, reference);
        shown["instance"] = json!(component.instance);
        shown
    });
    Ok(json!({
        "panes": panes,
        "selected": {
            "items": pages::first_if_any(&items)?,
            "feature": selected.feature,
            "shapes": pages::first_if_any(&selected.shapes)?,
            "component": component,
        },
        "busy_with": busy_with,
        "settings_open": settings_open,
    }))
}

fn named(item: &str, reference: Option<String>) -> Value {
    let mut shown = json!({ "item": item });
    if let Some(reference) = reference {
        shown["reference"] = json!(reference);
    }
    shown
}

/// Of the component that an item is or belongs to.
fn reference(project: &ProjectView<'_>, document: Option<ChangedItem>, item: &str) -> Option<String> {
    match document? {
        ChangedItem::Board(board) => on_board(project, board, item),
        ChangedItem::Circuit(circuit) => {
            let (PageItem::Unit { component, .. }
            | PageItem::Caption { component, .. }
            | PageItem::Pin { component, .. }) = item.parse().ok()?
            else {
                return None;
            };
            Some(project.circuit(circuit).ok()?.circuit.component(component)?.reference.clone())
        }
        _ => None,
    }
}

fn on_board(project: &ProjectView<'_>, board: BoardId, item: &str) -> Option<String> {
    let owner = item.parse::<BoardItem>().ok()?.owner()?;
    let state = project.board(board).ok()?;
    Some(state.footprints.iter().find(|footprint| footprint.owner == owner)?.reference.clone())
}
