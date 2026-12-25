//! Looking for parts of circuits.

use allsmith_electronics_model::{Footprint, LibraryRef, Symbol};
use allsmith_part_library::{PartKind, PartSource, Query};
use allsmith_session::SessionError;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    changes::to_json,
    pages,
    tool::{Outcome, Tool},
    workspace::Workspace,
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
long list goes on with `start` set to the `next_start` of the reply.

Example: get_library_item {kind: \"symbol\", name: \"Device:R\"}";

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct GetLibraryItem {
    kind: PartKind,
    /// Library and name, as search_library returns it.
    name: LibraryRef,
    #[serde(default)]
    start: usize,
}

pub fn tools() -> Vec<Tool> {
    vec![
        Tool::design("search_library", SEARCH_LIBRARY, search_library).read_only(),
        Tool::design("get_library_item", GET_LIBRARY_ITEM, get_library_item).read_only(),
    ]
}

fn search_library(workspace: &mut dyn Workspace, query: Query) -> Outcome {
    to_json(&workspace.electronic_parts().search(&query).map_err(SessionError::from)?)
}

fn get_library_item(workspace: &mut dyn Workspace, arguments: GetLibraryItem) -> Outcome {
    let GetLibraryItem { kind, name, start } = arguments;
    let parts = workspace.electronic_parts();
    Ok(match kind {
        PartKind::Symbol => symbol(&parts.symbol(&name).map_err(SessionError::from)?, start),
        PartKind::Footprint => footprint(&parts.footprint(&name).map_err(SessionError::from)?, start),
    })
}

fn symbol(symbol: &Symbol, start: usize) -> Value {
    let pins = symbol.units.iter().zip(1..).flat_map(|(unit, number)| {
        let pins = unit.pins.iter();
        pins.map(move |pin| json!({ "number": pin.number, "name": pin.name, "kind": pin.kind, "unit": number }))
    });
    let mut reply = json!({
        "name": symbol.source,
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

fn footprint(footprint: &Footprint, start: usize) -> Value {
    let mut reply = json!({
        "name": footprint.source,
        "description": footprint.description,
        "mount": footprint.mount,
        "height": footprint.height,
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
