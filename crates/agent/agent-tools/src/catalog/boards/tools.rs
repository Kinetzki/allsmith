use std::collections::BTreeMap;

use allsmith_doc_model::BoardId;
use allsmith_electronics_state::BoardState;
use allsmith_session::{BoardTool, BoardWork, CheckedItem};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::reading::name;
use crate::{
    changes,
    checks::Earlier,
    pages,
    tool::Outcome,
    workspace::{self, Workspace},
};

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UseBoardTool {
    /// The `revision` of the last result you read.
    base_revision: u64,
    board: BoardId,
    tool: BoardTool,
}

pub fn use_board_tool(workspace: &mut dyn Workspace, arguments: UseBoardTool) -> Outcome {
    let UseBoardTool { base_revision, board, tool } = arguments;
    let earlier = Earlier::around(&workspace.view(), CheckedItem::Board(board))?;
    let work = workspace.use_board_tool(base_revision, board, tool)?;
    let BoardWork { outcome, done, left_out, to_check, not_judged } = work;
    let after = workspace.view();
    let state = workspace::board(&after, board)?;
    let more = vec![
        ("done", pages::first_of(&standing(&state, &done))?),
        ("left_out", pages::first_if_any(&left_out)?),
        ("to_check", pages::first_if_any(&to_check)?),
        ("not_judged", pages::first_if_any(&not_judged)?),
    ];
    let mut reply = changes::describe(&after.snapshot(), &outcome, more)?;
    reply["open_connections"] = json!(state.open_connections.len());
    earlier.compare(&after, &outcome, &mut reply)?;
    Ok(reply)
}

/// Components with their new places, in the words of `place`. Everything else by the name of its item.
fn standing(state: &BoardState, items: &[String]) -> Vec<Value> {
    let footprints: BTreeMap<_, _> = state.footprints.iter().map(|placed| (placed.owner.to_string(), placed)).collect();
    let shown = |item: &String| match footprints.get(item) {
        Some(placed) => json!({ "component": name(placed), "at": placed.at, "angle": placed.angle }),
        None => json!(item),
    };
    items.iter().map(shown).collect()
}
