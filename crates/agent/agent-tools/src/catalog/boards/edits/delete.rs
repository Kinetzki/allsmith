use allsmith_electronics_model::BoardEdit;
use allsmith_electronics_state::{BoardItem, FootprintOwner, UnknownItem};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{errors, tool::Outcome};

/// Takes tracks, vias, areas, texts, drawings and footprints without a component away.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(inline)]
pub struct Delete {
    /// Each by its `item` in get_board, such as `track:<uuid>`.
    items: Vec<String>,
}

impl Delete {
    pub fn resolve(self) -> Outcome<BoardEdit> {
        let (mut tracks, mut vias, mut areas) = (Vec::new(), Vec::new(), Vec::new());
        let (mut texts, mut drawings, mut loose) = (Vec::new(), Vec::new(), Vec::new());
        for name in &self.items {
            match name.parse().map_err(|unknown: UnknownItem| errors::invalid(format!("items: {unknown}")))? {
                BoardItem::Track(id) => tracks.push(id),
                BoardItem::Via(id) => vias.push(id),
                BoardItem::Area(id) => areas.push(id),
                BoardItem::Text(id) => texts.push(id),
                BoardItem::Drawing(id) => drawings.push(id),
                BoardItem::Footprint(FootprintOwner::Loose(id)) => loose.push(id),
                BoardItem::Caption { .. } => {
                    return Err(errors::invalid(format!(
                        "items: {name} belongs to a component. Hide it with place_text instead"
                    )));
                }
                BoardItem::Footprint(FootprintOwner::Component(_)) | BoardItem::Pad { .. } => {
                    return Err(errors::invalid(format!(
                        "items: {name} belongs to a component. Take that off the board, or delete it in the schematic"
                    )));
                }
            }
        }
        Ok(BoardEdit::Delete { tracks, vias, areas, texts, drawings, loose })
    }
}
