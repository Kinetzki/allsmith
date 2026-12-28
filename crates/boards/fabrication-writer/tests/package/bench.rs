use std::{collections::BTreeMap, sync::Arc};

use allsmith_electronics_model::{
    testing::{Sample, chip},
    *,
};
use allsmith_electronics_state::{
    BoardState, CircuitState, FilledArea, FootprintOwner, Netlist, Outline, PlacedFootprint,
};
use allsmith_fabrication_writer::package;

use crate::reader::Package;

pub fn mm(x: f64, y: f64) -> Point {
    Point::try_from([x, y]).unwrap()
}

pub fn long(mm: f64) -> Length {
    Length::try_from(mm).unwrap()
}

pub fn size(width: f64, height: f64) -> Size {
    Size::new(long(width), long(height))
}

pub fn ratio(factor: f64) -> Ratio {
    Ratio::try_from(factor).unwrap()
}

pub fn round(diameter: f64) -> PadShape {
    PadShape::Circle { diameter: long(diameter) }
}

pub fn rectangle(width: f64, height: f64) -> PadShape {
    PadShape::Rectangle { size: size(width, height) }
}

pub fn polygon(corners: &[[f64; 2]]) -> Shape {
    Shape::Polygon { points: corners.iter().map(|[x, y]| mm(*x, *y)).collect() }
}

/// Number 1, in the middle of its footprint. Its hole, if it has one, is 1 mm wide.
pub fn pad(kind: PadKind, shape: PadShape, layers: &[&str]) -> Pad {
    Pad {
        number: "1".into(),
        kind,
        at: Point::ORIGIN,
        angle: Angle::ZERO,
        shape,
        offset: Point::ORIGIN,
        hole: matches!(kind, PadKind::Through | PadKind::Hole).then(|| size(1.0, 1.0)),
        layers: LayerSet::from_names(layers.iter().copied()).unwrap(),
        rules: PadRules::default(),
    }
}

/// The same on the front, for a part that is soldered onto the board.
pub fn surface(shape: PadShape) -> Pad {
    pad(PadKind::Surface, shape, &["F.Cu", "F.Mask", "F.Paste"])
}

/// A disc of this diameter, joined with drawings, each with the width of its pen and whether it is filled.
pub fn own_shape(base: f64, drawings: Vec<(Shape, f64, bool)>) -> PadShape {
    let drawings = drawings.into_iter().map(|(shape, width, filled)| PadDrawing { shape, width: long(width), filled });
    PadShape::Custom { base: PadBase::Circle, size: size(base, base), drawings: drawings.collect() }
}

/// With nothing but these pads.
pub fn footprint(pads: Vec<Pad>) -> Footprint {
    let mut footprint = Footprint { pads, drawings: Vec::new(), ..chip("X") };
    footprint.reference_text.place.hidden = true;
    footprint.value_text.place.hidden = true;
    footprint
}

/// From a library, without any pads.
pub fn named(name: &str) -> Footprint {
    let source = Some(LibraryRef::new("Samples", name));
    Footprint { source, ..footprint(Vec::new()) }
}

pub fn circuit_of(sample: &Sample) -> CircuitState {
    CircuitState {
        circuit: Arc::new(sample.circuit.clone()),
        symbols: Default::default(),
        footprints: Some(sample.footprints.iter().map(|own| (own.id, Arc::clone(own))).collect()),
        simulation_models: Default::default(),
        netlist: Netlist::default(),
        problems: Vec::new(),
    }
}

/// Places every component of the circuit.
pub fn placed(sample: &Sample) -> Bench {
    let mut bench = Bench::new(2);
    for (component, column) in sample.circuit.components.iter().zip(1..) {
        let placed = bench.place(&component.reference, chip("R_0603"), 5.0 * f64::from(column), 15.0);
        placed.owner = FootprintOwner::Component(component.id);
        placed.value = component.value.clone();
        placed.is_fitted = component.fitted;
        placed.presence = component.presence;
    }
    bench
}

/// A board of 50 by 30 mm that is filled piece by piece.
pub struct Bench {
    pub board: Board,
    pub outline: Outline,
    pub footprints: Vec<PlacedFootprint>,
    pub areas: Vec<Arc<FilledArea>>,
    pub bare_vias: BTreeMap<ViaId, LayerSet>,
}

impl Bench {
    pub fn new(copper_layers: u8) -> Self {
        let edge = vec![mm(0.0, 0.0), mm(50.0, 0.0), mm(50.0, 30.0), mm(0.0, 30.0)];
        Self {
            board: Board { copper_layers, ..Board::new(BoardId::new(), "Main", None) },
            outline: Outline::Closed { edge, cutouts: Vec::new() },
            footprints: Vec::new(),
            areas: Vec::new(),
            bare_vias: BTreeMap::new(),
        }
    }

    /// On the front, fitted, and without nets.
    pub fn place(&mut self, reference: &str, footprint: Footprint, x: f64, y: f64) -> &mut PlacedFootprint {
        self.footprints.push(PlacedFootprint {
            owner: FootprintOwner::Component(ComponentId::new()),
            reference: reference.into(),
            value: String::new(),
            nets: vec![None; footprint.pads.len()],
            footprint: Arc::new(footprint),
            at: mm(x, y),
            angle: Angle::ZERO,
            side: Side::Front,
            is_placed: true,
            is_locked: false,
            is_fitted: true,
            presence: Presence::default(),
            reference_place: None,
            value_place: None,
            copper_layers: self.board.copper_layers,
        });
        self.footprints.last_mut().unwrap()
    }

    pub fn draw(&mut self, layer: &str, shape: Shape, width: f64, filled: bool) {
        let drawing = LayerDrawing { layer: layer.parse().unwrap(), shape, width: long(width), filled };
        self.board.drawings.push(Arc::new(BoardDrawing { id: MarkId::new(), drawing, net: None }));
    }

    pub fn state(&self) -> BoardState {
        BoardState {
            board: Arc::new(self.board.clone()),
            outline: self.outline.clone(),
            footprints: self.footprints.iter().cloned().map(Arc::new).collect(),
            open_connections: Vec::new(),
            areas: self.areas.clone(),
            bare_vias: self.bare_vias.clone(),
            problems: Vec::new(),
            is_settled: true,
        }
    }

    pub fn package(&self) -> Package {
        Package::open(&package(&self.state(), None).unwrap())
    }
}
