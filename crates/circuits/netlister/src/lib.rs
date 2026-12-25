//! Works out which pins of a circuit are connected. Nothing here performs I/O.

mod drawing;
mod joined;
mod names;
mod netlist;
mod parts;
mod pins;
mod places;
mod runs;
mod wiring;

use std::{collections::BTreeMap, sync::Arc};

use allsmith_electronics_model::{Circuit, Page, Symbol, SymbolId};
use allsmith_electronics_state::Netlist;

use crate::{drawing::Drawing, parts::Part, wiring::Wiring};

/// A pin that nothing connects belongs to no net. `symbols` are those that the circuit uses; one that is missing has
/// only the pins that its component names (A168).
pub fn nets(circuit: &Circuit, symbols: &BTreeMap<SymbolId, Arc<Symbol>>) -> Netlist {
    // Sorted, so that nothing depends on the order in which the document lists them.
    let mut pages: Vec<&Page> = circuit.pages.iter().map(Arc::as_ref).collect();
    pages.sort_by_key(|page| page.id);
    let parts = symbols.iter().map(|(id, symbol)| (*id, Part::new(symbol))).collect();
    let pins = pins::pins_of(circuit, &pages, &parts);
    let drawing = Drawing::new(&pages, symbols, &pins);
    netlist::netlist(&pages, &pins, Wiring::new(&drawing, &pins))
}
