//! A project with one circuit, and a library that remembers what it was asked for.
#![allow(dead_code, unused_imports)]

mod numbers;
mod order;
mod steps;

use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use allsmith_circuit_drafter::{CircuitStep, DraftError, Parts};
use allsmith_doc_model::{Command, DocError, Project};
use allsmith_electronics_model::{testing::Sample, *};
use allsmith_electronics_state::{CircuitState, Netlist};

pub use numbers::Numbers;
pub use order::*;
pub use steps::*;

#[derive(Clone, Default)]
pub struct Library {
    pub symbols: Vec<Symbol>,
    pub footprints: Vec<Footprint>,
    /// By the name of their symbol.
    pub simulations: Vec<(LibraryRef, SimulationModel, Vec<ModelCopy>)>,
    pub asked: RefCell<Vec<String>>,
}

impl Parts for Library {
    type Error = String;

    fn symbol(&self, name: &LibraryRef) -> Result<Symbol, String> {
        self.asked.borrow_mut().push(name.to_string());
        let found = self.symbols.iter().find(|symbol| symbol.source.as_ref() == Some(name));
        found.cloned().ok_or_else(|| format!("no symbol {name}"))
    }

    fn footprint(&self, name: &LibraryRef) -> Result<Footprint, String> {
        self.asked.borrow_mut().push(name.to_string());
        let found = self.footprints.iter().find(|footprint| footprint.source.as_ref() == Some(name));
        found.cloned().ok_or_else(|| format!("no footprint {name}"))
    }

    fn simulation(&self, symbol: &LibraryRef) -> Option<(SimulationModel, Vec<ModelCopy>)> {
        let (_, model, copies) = self.simulations.iter().find(|(known, ..)| known == symbol)?;
        Some((model.clone(), copies.clone()))
    }
}

#[derive(Clone)]
pub struct Bench {
    pub project: Project,
    pub library: Library,
}

impl Bench {
    /// A project with the circuit and the parts of the sample. Its library has the same parts.
    pub fn new(sample: Sample) -> Self {
        let mut project = Project::new("Test");
        let symbols = sample.symbols.iter().map(|symbol| Symbol { id: SymbolId::new(), ..Symbol::clone(symbol) });
        let footprints = sample.footprints.iter();
        let footprints = footprints.map(|part| Footprint { id: FootprintId::new(), ..Footprint::clone(part) });
        let library = Library { symbols: symbols.collect(), footprints: footprints.collect(), ..Library::default() };
        (project.symbols, project.footprints) = (sample.symbols, sample.footprints);
        project.circuits = vec![Arc::new(sample.circuit)];
        Self { project, library }
    }

    /// Nothing has been copied from the library yet.
    pub fn empty() -> Self {
        let mut bench = Self::new(Sample::new());
        (bench.project.symbols, bench.project.footprints) = (Vec::new(), Vec::new());
        bench
    }

    pub fn circuit(&self) -> &Circuit {
        &self.project.circuits[0]
    }

    pub fn page(&mut self) -> &mut Page {
        Arc::make_mut(&mut Arc::make_mut(&mut self.project.circuits[0]).pages[0])
    }

    pub fn first_page(&self) -> &Page {
        &self.circuit().pages[0]
    }

    pub fn component(&self, reference: &str) -> &Component {
        self.circuit().by_reference(reference).expect("the component is in the circuit")
    }

    pub fn draw(&mut self, wires: impl IntoIterator<Item = (At, At)>) {
        self.page().wires.extend(wires.into_iter().map(|(from, to)| wire(from, to)));
    }

    /// What steps call the wire between these two points.
    pub fn wire_between(&self, from: At, to: At) -> String {
        let ends = [point(from), point(to)];
        let mut wires = self.first_page().wires.iter();
        let wire = wires.find(|wire| ends == [wire.from, wire.to] || ends == [wire.to, wire.from]);
        format!("wire:{}", wire.expect("there is a wire between these points").id)
    }

    /// Puts a component somewhere else, whatever that does to its nets.
    pub fn stand(&mut self, reference: &str, at: At) {
        let mut components = Arc::make_mut(&mut self.project.circuits[0]).components.iter_mut();
        let component = components.find(|component| component.reference == reference);
        Arc::make_mut(component.expect("the component is in the circuit")).units[0].at = point(at);
    }

    /// Of a component with one unit, or the first of several.
    pub fn place(&self, reference: &str) -> UnitPlace {
        self.component(reference).units[0]
    }

    /// Where a pin ends, such as `R1.2`.
    pub fn end(&self, pin: &str) -> At {
        let (reference, number) = pin.split_once('.').expect("a reference and a number");
        let component = self.component(reference);
        let symbol = self.project.catalog().symbol(component.symbol).expect("the project has the symbol");
        let ends = component.units.iter().flat_map(|place| {
            let pins = symbol.units[usize::from(place.unit) - 1].pins.iter().filter(|pin| pin.number == number);
            pins.map(|pin| place.frame().point(pin.at))
        });
        micrometres(ends.into_iter().next().expect("the pin stands on a page"))
    }

    /// Of the first page, in order, each from its lower left end.
    pub fn wires(&self) -> Vec<(At, At)> {
        ordered(self.first_page().wires.iter().map(|wire| (micrometres(wire.from), micrometres(wire.to))))
    }

    /// What is written at the pins of a component, such as `1: SDA, 2: unused`.
    pub fn written(&self, reference: &str) -> String {
        let pins = self.component(reference).pins.iter().map(|(number, usage)| match usage {
            PinUse::Net { net, .. } => format!("{number}: {net}"),
            PinUse::Unused => format!("{number}: unused"),
        });
        pins.collect::<Vec<_>>().join(", ")
    }

    pub fn state(&self) -> CircuitState {
        let symbols: BTreeMap<_, _> =
            self.project.symbols.iter().map(|symbol| (symbol.id, Arc::clone(symbol))).collect();
        let netlist = allsmith_netlister::nets(self.circuit(), &symbols);
        let circuit = Arc::clone(&self.project.circuits[0]);
        let simulation_models = BTreeMap::new();
        CircuitState { circuit, symbols, footprints: None, simulation_models, netlist, problems: Vec::new() }
    }

    pub fn nets(&self) -> Netlist {
        self.state().netlist
    }

    /// Each net with its pins, such as `SDA` with `R1.1` and `U1.3`.
    pub fn connected(&self) -> BTreeMap<String, BTreeSet<String>> {
        let netlist = self.nets();
        let pins = netlist.nets().iter().map(|net| {
            let pins = net.pins.iter().map(|pin| {
                let component = self.circuit().component(pin.component).expect("the component is in the circuit");
                format!("{}.{}", component.reference, pin.number)
            });
            (net.name.to_string(), pins.collect())
        });
        pins.collect()
    }

    /// The pins of a net, such as `R1.1 U1.3`.
    pub fn pins_on(&self, net: &str) -> String {
        self.connected().remove(net).unwrap_or_default().into_iter().collect::<Vec<_>>().join(" ")
    }

    /// Points of everything that the page shows, at most half a millimetre apart, by what it belongs to: the id of a
    /// component, wire, name, supply symbol or text.
    pub fn shown(&self, page: PageId) -> BTreeMap<String, Vec<Point>> {
        let scene = allsmith_flat_view::page(&self.state(), page).expect("the circuit has the page");
        let mut shown: BTreeMap<String, Vec<Point>> = BTreeMap::new();
        let place = |[x, y]: [f32; 2]| Point::try_from([f64::from(x), f64::from(y)]).expect("a place on the page");
        for piece in &scene.pieces {
            let mut show = |item: u32, points: Vec<Point>| {
                if let Some(owner) = piece.item(item).and_then(|item| item.split(':').nth(1)) {
                    shown.entry(owner.to_owned()).or_default().extend(points);
                }
            };
            for ([x, y, to_x, to_y, _], [item]) in piece.strokes.iter().zip(&piece.stroke_items) {
                let pieces = ((to_x - x).hypot(to_y - y) / 0.5).ceil().max(1.0);
                let along = |part: f32| place([x + (to_x - x) * part, y + (to_y - y) * part]);
                show(*item, (0..=pieces as u32).map(|index| along(index as f32 / pieces)).collect());
            }
            for (corners, [item]) in piece.triangles.iter().zip(&piece.triangle_items) {
                show(*item, corners.map(|corner| place(piece.corners[corner as usize])).into());
            }
        }
        shown
    }

    pub fn draft(&self, steps: &[CircuitStep]) -> Result<Vec<Command>, DraftError<String>> {
        allsmith_circuit_drafter::draft(&self.project, self.circuit().id, &self.nets(), steps, &self.library)
    }

    /// Whether the step could be carried out.
    pub fn try_change(&mut self, step: CircuitStep) -> bool {
        let is_possible = self.draft(std::slice::from_ref(&step)).is_ok();
        if is_possible {
            self.change(&[step]);
        }
        is_possible
    }

    /// Carries out the steps in the project.
    pub fn change(&mut self, steps: &[CircuitStep]) -> Vec<Command> {
        let commands = self.draft(steps).expect("the steps can be carried out");
        for command in &commands {
            self.project = allsmith_doc_model::apply(&self.project, command).expect("the command can be applied");
        }
        commands
    }
}

/// In micrometres.
pub type At = (i64, i64);

pub fn point((x, y): At) -> Point {
    Point::um(x, y)
}

fn micrometres(point: Point) -> At {
    assert_eq!((point.x % 1_000, point.y % 1_000), (0, 0), "{point:?}");
    (point.x / 1_000, point.y / 1_000)
}

/// Wires in order, each from its lower left end.
pub fn ordered(wires: impl IntoIterator<Item = (At, At)>) -> Vec<(At, At)> {
    let mut wires: Vec<_> = wires.into_iter().map(|(from, to)| (from.min(to), from.max(to))).collect();
    wires.sort_unstable();
    wires
}

/// The wires that run from point to point.
pub fn run(points: &[At]) -> impl Iterator<Item = (At, At)> {
    points.windows(2).map(|ends| (ends[0], ends[1]))
}

pub fn wire(from: At, to: At) -> Arc<Wire> {
    Arc::new(Wire { id: WireId::new(), from: point(from), to: point(to) })
}

/// `U1`, `R1` and `R2` on one page.
pub fn sample() -> Sample {
    Sample::new().with("MCU", &["U1"]).with("R", &["R1", "R2"])
}

/// Where the pins of the sample's `R1` end.
pub const R1_1: At = (50_800, 105_410);
pub const R1_2: At = (50_800, 97_790);

/// Three gates that are drawn like resistors.
pub fn gates() -> Symbol {
    let mut symbol = testing::two_pins("Gates", "U");
    let units = [["1", "2"], ["3", "4"], ["5", "6"]].map(|numbers| {
        let mut unit = symbol.units[0].clone();
        unit.pins.iter_mut().zip(numbers).for_each(|(pin, number)| pin.number = number.into());
        unit
    });
    symbol.units = units.into();
    symbol
}

pub fn refused(field: &str, reason: &str) -> DraftError<String> {
    DraftError::Refused(DocError::InvalidArgs { field: field.into(), reason: reason.into() })
}
