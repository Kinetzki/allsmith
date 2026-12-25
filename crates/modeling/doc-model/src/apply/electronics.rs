use std::sync::Arc;

use allsmith_electronics_model::{
    Board, BoardEdit, Circuit, CircuitEdit, Component, Footprint, FootprintEdit, Symbol, SymbolEdit,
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

/// What the components say about their pins goes along with the numbers.
pub(super) fn renumber_pins(project: &mut Project, symbol: SymbolId, renumbered: &Renumbered) {
    if renumbered.is_empty() {
        return;
    }
    for circuit in &mut project.circuits {
        let has_it = |component: &Component| component.symbol == symbol && !component.pins.is_empty();
        if !circuit.components.iter().any(|component| has_it(component)) {
            continue;
        }
        for component in Arc::make_mut(circuit).components.iter_mut().filter(|component| has_it(component)) {
            let component = Arc::make_mut(component);
            let pins = std::mem::take(&mut component.pins).into_iter();
            component.pins =
                pins.map(|(number, usage)| (renumbered.get(&number).cloned().unwrap_or(number), usage)).collect();
        }
    }
}
