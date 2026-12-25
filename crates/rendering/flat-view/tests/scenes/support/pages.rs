//! Pages to be drawn.

use std::sync::Arc;

use allsmith_electronics_model::{Component, Symbol, TextStyle, testing::Sample};
use allsmith_electronics_state::{CircuitState, Netlist};
use allsmith_flat_scene::FlatScene;
use allsmith_flat_view::page;

/// KiCad's pen of 6 mil.
pub const PEN: f64 = 0.1524;

pub fn state(sample: &Sample) -> CircuitState {
    CircuitState {
        circuit: Arc::new(sample.circuit.clone()),
        symbols: sample.symbols.iter().map(|symbol| (symbol.id, symbol.clone())).collect(),
        footprints: None,
        netlist: Netlist::default(),
        problems: Vec::new(),
    }
}

pub fn first_page(sample: &Sample) -> FlatScene {
    page(&state(sample), sample.circuit.pages[0].id).expect("the page is there")
}

pub fn component<'a>(sample: &'a mut Sample, reference: &str) -> &'a mut Component {
    let mut components = sample.circuit.components.iter_mut();
    Arc::make_mut(components.find(|component| component.reference == reference).expect("the component is there"))
}

pub fn symbol<'a>(sample: &'a mut Sample, name: &str) -> &'a mut Symbol {
    Arc::make_mut(sample.symbols.iter_mut().find(|symbol| symbol.name == name).expect("the symbol is there"))
}

/// As many as the pen draws for this text.
pub fn pen_strokes(text: &str) -> usize {
    TextStyle::PAGE.patches(text).len()
}
