use std::collections::BTreeSet;

use allsmith_doc_model::{BoardId, ComponentId};
use allsmith_electronics_state::FootprintOwner;
use allsmith_session::{Arranged, CheckedItem, ProjectView};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::edits::desk::Desk;
use crate::{
    changes,
    checks::Earlier,
    errors, pages,
    tool::Outcome,
    workspace::{self, Workspace},
};

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ArrangeBoard {
    /// The `revision` of the last result you read.
    base_revision: u64,
    board: BoardId,
    /// References. All components without a place when left out.
    components: Option<Vec<String>>,
}

pub fn arrange_board(workspace: &mut dyn Workspace, arguments: ArrangeBoard) -> Outcome {
    let ArrangeBoard { base_revision, board, components } = arguments;
    let before = workspace.view();
    let components = components.map(|names| chosen(&before, board, &names)).transpose()?;
    let earlier = Earlier::around(&before, CheckedItem::Board(board))?;
    let Arranged { outcome, placed, without_room } = workspace.arrange(base_revision, board, components)?;
    let more = vec![("placed", json!(placed)), ("without_room", pages::first_of(&without_room)?)];
    let after = workspace.view();
    let mut reply = changes::describe(&after.snapshot(), &outcome, more)?;
    reply["open_connections"] = json!(workspace::board(&after, board)?.open_connections.len());
    earlier.compare(&after, &outcome, &mut reply)?;
    Ok(reply)
}

fn chosen(view: &ProjectView<'_>, board: BoardId, names: &[String]) -> Outcome<BTreeSet<ComponentId>> {
    let (snapshot, state) = (view.snapshot(), workspace::board(view, board)?);
    let parts = view.electronic_parts();
    let desk = Desk::new(&snapshot.project, &state, &parts);
    let component = |name: &String| match desk.owner(name)? {
        FootprintOwner::Component(id) => Ok(id),
        FootprintOwner::Loose(_) => {
            Err(errors::invalid(format!("{name} is no component of the schematic. Place it with edit_board")))
        }
    };
    names.iter().map(component).collect()
}
