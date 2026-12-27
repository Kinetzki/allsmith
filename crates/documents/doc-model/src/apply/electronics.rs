use std::sync::Arc;

use allsmith_electronics_model::{
    Board, BoardEdit, Circuit, CircuitEdit, Footprint, FootprintEdit, Symbol, SymbolEdit,
    apply::{self, Renumbered},
};

use crate::{
    BoardId, CircuitId, DocError, FootprintId, Project, SymbolId,
    lookup::find,
    validate::{electronics::outline, values::Within},
};

pub(crate) fn edited_circuit(project: &Project, id: CircuitId, edits: &[CircuitEdit]) -> Result<Circuit, DocError> {
    apply::edited_circuit(find(&project.circuits, id)?, project.catalog(), edits)
}

pub(crate) fn edited_board(project: &Project, id: BoardId, edits: &[BoardEdit]) -> Result<Board, DocError> {
    let board = find(&project.boards, id)?;
    for (index, edit) in edits.iter().enumerate() {
        if let BoardEdit::SetOutline { outline: new } = edit {
            outline(project, new).within("outline").within_item("edits", index)?;
        }
    }
    let circuit = project.circuit_of(board).map(AsRef::as_ref);
    apply::edited_board(board, circuit, project.catalog(), edits)
}

pub(crate) fn edited_symbol(
    project: &Project,
    id: SymbolId,
    edits: &[SymbolEdit],
) -> Result<(Symbol, Renumbered), DocError> {
    apply::corrected_symbol(find(&project.symbols, id)?, edits)
}

pub(crate) fn edited_footprint(
    project: &Project,
    id: FootprintId,
    edits: &[FootprintEdit],
) -> Result<Footprint, DocError> {
    apply::corrected_footprint(find(&project.footprints, id)?, edits)
}

/// What the circuits say about the pins goes along with the numbers.
pub(super) fn renumber_pins(project: &mut Project, symbol: SymbolId, renumbered: &Renumbered) {
    if renumbered.is_empty() {
        return;
    }
    for circuit in &mut project.circuits {
        if let Some(changed) = apply::renumbered_circuit(circuit, symbol, renumbered) {
            *circuit = Arc::new(changed);
        }
    }
}
