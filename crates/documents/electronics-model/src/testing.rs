//! Samples for the tests of everything that works with circuits and boards.

mod every_item;
pub mod large;
mod parts;
pub mod simulating;

use std::sync::Arc;

pub use every_item::{every_board_item, every_circuit_item};
pub use parts::{chip, controller, header, supply, two_pins};

use crate::*;

/// A circuit with one page and nothing on it, and the symbols and footprints to fill it.
///
/// Symbols: `R` and `C` with pins 1 and 2, the controller `MCU`, and the supplies `GND` and `+3V3`.
/// Footprints: `R_0603` and the plated `Pins_1x02`.
#[derive(Debug, Clone)]
pub struct Sample {
    pub symbols: Vec<Arc<Symbol>>,
    pub footprints: Vec<Arc<Footprint>>,
    /// None until a test brings some.
    pub simulation_models: Vec<Arc<SimulationModel>>,
    pub circuit: Circuit,
}

impl Default for Sample {
    fn default() -> Self {
        let symbols = [two_pins("R", "R"), two_pins("C", "C"), controller(), supply("GND"), supply("+3V3")];
        Self {
            symbols: symbols.into_iter().map(Arc::new).collect(),
            footprints: [chip("R_0603"), header("Pins_1x02")].into_iter().map(Arc::new).collect(),
            simulation_models: Vec::new(),
            circuit: Circuit::new(CircuitId::new(), "Main", vec![Arc::new(Page::new(PageId::new(), "Page 1"))]),
        }
    }
}

impl Sample {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn catalog(&self) -> Catalog<'_> {
        Catalog { symbols: &self.symbols, footprints: &self.footprints, simulation_models: &self.simulation_models }
    }

    pub fn symbol(&self, name: &str) -> &Arc<Symbol> {
        self.symbols.iter().find(|symbol| symbol.name == name).expect("the sample has this symbol")
    }

    pub fn footprint(&self, name: &str) -> &Arc<Footprint> {
        self.footprints.iter().find(|footprint| footprint.name == name).expect("the sample has this footprint")
    }

    /// Each stands 25.4 mm to the right of the one before.
    pub fn component(&self, symbol: &str, reference: &str) -> Component {
        let column = self.circuit.components.len() as i64;
        Component {
            id: ComponentId::new(),
            reference: reference.into(),
            value: String::new(),
            symbol: self.symbol(symbol).id,
            footprint: Some(self.footprint("R_0603").id),
            units: vec![UnitPlace {
                unit: 1,
                page: self.circuit.pages[0].id,
                at: Point::um(25_400 * (column + 1), 101_600),
                turn: Turn::None,
                mirrored: false,
                reference_text: None,
                value_text: None,
            }],
            pins: Default::default(),
            fitted: true,
            presence: Presence::default(),
            fields: Default::default(),
            simulation: None,
        }
    }

    pub fn with(mut self, symbol: &str, references: &[&str]) -> Self {
        for reference in references {
            self.circuit.components.push(Arc::new(self.component(symbol, reference)));
        }
        self
    }

    /// Writes the name at pins such as `("R1", "2")`.
    pub fn connect(mut self, net: &str, pins: &[(&str, &str)]) -> Self {
        for (reference, pin) in pins {
            let component = self.circuit.components.iter_mut().find(|component| component.reference == *reference);
            let component = Arc::make_mut(component.expect("the component is in the circuit"));
            component.pins.insert((*pin).into(), PinUse::net(net.into()));
        }
        self
    }

    pub fn page(&mut self) -> &mut Page {
        Arc::make_mut(&mut self.circuit.pages[0])
    }

    pub fn id_of(&self, reference: &str) -> ComponentId {
        self.circuit.by_reference(reference).expect("the component is in the circuit").id
    }

    /// 50 by 30 mm with the components in a row, 10 mm apart.
    pub fn board(&self) -> Board {
        let mut board = Board::new(BoardId::new(), "Main", Some(self.circuit.id));
        board.outline =
            BoardOutline::Own { shapes: vec![Shape::Rectangle { from: Point::ORIGIN, to: Point::um(50_000, 30_000) }] };
        let places = self.circuit.components.iter().zip(1..).map(|(component, column)| Placement {
            component: component.id,
            at: Point::um(10_000 * column, 15_000),
            angle: Angle::ZERO,
            side: Side::Front,
            locked: false,
            reference_text: None,
            value_text: None,
        });
        board.placements = places.map(Arc::new).collect();
        board
    }
}

pub fn track(net: &str, layer: CopperLayer, points: &[Point]) -> Vec<Arc<Track>> {
    let pieces = points.windows(2).map(|piece| Track {
        id: TrackId::new(),
        net: Some(net.into()),
        layer,
        width: Length::from_um(200),
        from: piece[0],
        to: piece[1],
    });
    pieces.map(Arc::new).collect()
}

pub fn via(net: &str, at: Point) -> Arc<Via> {
    Arc::new(Via {
        id: ViaId::new(),
        net: Some(net.into()),
        at,
        diameter: Length::from_um(600),
        hole: Length::from_um(300),
        from: CopperLayer::FRONT,
        to: CopperLayer::BACK,
        rings: ViaRings::All,
    })
}
