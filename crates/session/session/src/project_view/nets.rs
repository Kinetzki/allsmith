//! Which net something on a page or a board belongs to.

use allsmith_electronics_model::NetName;
use allsmith_electronics_state::{BoardItem, BoardState, CircuitState, PageItem, UnknownItem};

use super::ProjectView;
use crate::{ErrorCode, SceneRequest, SessionError};

impl ProjectView<'_> {
    /// Of an item by the name that its scene gives it. `None` when it belongs to no net or is no longer there.
    pub fn net_of(&self, place: &SceneRequest, item: &str) -> Result<Option<NetName>, SessionError> {
        let unknown = |unknown: UnknownItem| SessionError::new(ErrorCode::InvalidArgs, unknown.to_string());
        Ok(match place {
            SceneRequest::Page { circuit, .. } => {
                let item = item.parse().map_err(unknown)?;
                on_page(self.model().circuit(*circuit)?, &item)
            }
            SceneRequest::Board { board, .. } => {
                let item = item.parse().map_err(unknown)?;
                on_board(self.model().board(*board)?, item)
            }
        })
    }
}

fn on_page(state: &CircuitState, item: &PageItem) -> Option<NetName> {
    let mut pages = state.circuit.pages.iter();
    match item {
        PageItem::Pin { component, number } => Some(state.netlist.net_at(*component, number)?.name.clone()),
        PageItem::Wire(id) => {
            let net = state.netlist.nets().iter().find(|net| net.wires.contains(id))?;
            Some(net.name.clone())
        }
        PageItem::Label(id) => {
            let label = pages.find_map(|page| page.labels.iter().find(|label| label.id == *id))?;
            Some(net_called(state, &label.net))
        }
        PageItem::Supply(id) => {
            let supply = pages.find_map(|page| page.supplies.iter().find(|supply| supply.id == *id))?;
            state.symbols.get(&supply.symbol)?.naming_pin()?;
            Some(net_called(state, &supply.net))
        }
        PageItem::Unit { .. } | PageItem::Caption { .. } | PageItem::Text(_) => None,
    }
}

/// Where wires join two names, which only a circuit from KiCad can have, the net has the first of them.
fn net_called(state: &CircuitState, name: &NetName) -> NetName {
    let meeting = state.netlist.meetings.iter().find(|meeting| meeting.names[1] == *name);
    meeting.map_or(name, |meeting| &meeting.names[0]).clone()
}

fn on_board(state: &BoardState, item: BoardItem) -> Option<NetName> {
    let board = &state.board;
    match item {
        BoardItem::Pad { owner, index } => state.footprint(owner)?.nets.get(index)?.clone(),
        BoardItem::Track(id) => board.tracks.iter().find(|track| track.id == id)?.net.clone(),
        BoardItem::Via(id) => board.vias.iter().find(|via| via.id == id)?.net.clone(),
        BoardItem::Area(id) => board.areas.iter().find(|area| area.id == id)?.kind.net().cloned(),
        BoardItem::Drawing(id) => board.drawings.iter().find(|drawing| drawing.id == id)?.net.clone(),
        BoardItem::Footprint(_) | BoardItem::Caption { .. } | BoardItem::Text(_) => None,
    }
}
