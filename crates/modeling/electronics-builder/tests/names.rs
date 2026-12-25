//! Two named nets never become one by accident (A118).

use std::sync::Arc;

use allsmith_doc_model::{Command, DocError, Project, apply};
use allsmith_electronics_builder::{ElectronicsState, Refusal, SolveSketch, follow_and_update, update};
use allsmith_electronics_model::{
    Circuit, CircuitEdit, Label, LabelId, PinUse, Point, Turn, Wire, WireId, testing::Sample,
};

/// Of parts that have none.
const NO_SKETCHES: SolveSketch<'static> = &|_, _| Err("there is none".to_owned());

struct Bench {
    project: Project,
    state: ElectronicsState,
}

impl Bench {
    fn new(sample: Sample) -> Self {
        let mut project = Project::new("Test");
        project.circuits.push(Arc::new(sample.circuit));
        (project.symbols, project.footprints) = (sample.symbols, sample.footprints);
        let state = update(&project, &ElectronicsState::default(), NO_SKETCHES);
        Self { project, state }
    }

    fn circuit(&self) -> &Circuit {
        &self.project.circuits[0]
    }

    fn change(&mut self, edits: Vec<CircuitEdit>) -> Result<(), Refusal> {
        let mut project = apply(&self.project, &Command::EditCircuit { circuit: self.circuit().id, edits })?;
        self.state = follow_and_update(&mut project, &self.state, NO_SKETCHES)?;
        self.project = project;
        Ok(())
    }

    fn names(&self) -> Vec<String> {
        let circuit = &self.state.circuits[&self.circuit().id];
        circuit.netlist.nets().iter().map(|net| net.name.to_string()).collect()
    }
}

/// Two wires, with the pins of R1 and R2 at their left ends and a name at each right end.
fn two_nets() -> Bench {
    let mut sample = Sample::new().with("R", &["R1", "R2"]);
    let pins = [0, 1].map(|index| {
        let place = sample.circuit.components[index].units[0];
        place.frame().point(sample.symbol("R").units[0].pins[0].at)
    });
    let page = sample.page();
    for (net, from) in ["SDA", "SCL"].into_iter().zip(pins) {
        let to = from + Point::um(0, 10_160);
        page.wires.push(Arc::new(Wire { id: WireId::new(), from, to }));
        page.labels.push(Arc::new(Label { id: LabelId::new(), net: net.into(), at: to, turn: Turn::None }));
    }
    Bench::new(sample)
}

fn wire_between(bench: &Bench) -> CircuitEdit {
    let page = &bench.circuit().pages[0];
    let (from, to) = (page.labels[0].at, page.labels[1].at);
    let (labels, supplies, texts) = Default::default();
    CircuitEdit::Draw { page: page.id, wires: vec![Wire { id: WireId::new(), from, to }], labels, supplies, texts }
}

fn rename(from: &str, to: &str, joins: bool) -> CircuitEdit {
    CircuitEdit::RenameNet { from: from.into(), to: to.into(), joins }
}

fn would_join(result: Result<(), Refusal>) -> [String; 2] {
    match result {
        Err(Refusal::Document(DocError::NetsWouldJoin { names })) => names,
        other => panic!("{other:?}"),
    }
}

#[test]
fn t_session_21_a_wire_joins_two_named_nets_only_when_told_which_name_stays() {
    let mut bench = two_nets();
    let wire = wire_between(&bench);
    assert_eq!(would_join(bench.change(vec![wire.clone()])), ["SCL", "SDA"]);
    assert_eq!(bench.names(), ["SCL", "SDA"]);
    bench.change(vec![rename("SCL", "SDA", true), wire]).unwrap();
    assert_eq!(bench.names(), ["SDA"]);
}

#[test]
fn t_session_21_a_name_at_a_pin_joins_nets_as_a_wire_does() {
    let mut bench = two_nets();
    let component = bench.circuit().components[0].id;
    let written =
        |net: &str| CircuitEdit::SetPins { component, pins: [("1".to_owned(), Some(PinUse::net(net.into())))].into() };
    assert_eq!(would_join(bench.change(vec![written("SCL")])), ["SCL", "SDA"]);
    assert_eq!(would_join(bench.change(vec![written("RX")])), ["RX", "SDA"], "also with a name that is new");
    bench.change(vec![written("SDA")]).unwrap();
}

#[test]
fn t_session_21_a_moved_symbol_must_not_touch_another_named_net() {
    let mut bench = two_nets();
    let [first, second] = [0, 1].map(|index| bench.circuit().components[index].clone());
    let moved = |to: Point| {
        let mut units = first.units.clone();
        units[0].at = to;
        CircuitEdit::SetUnits { component: first.id, units }
    };
    // Its own wire stays behind, so its pin lands between the ends of the other one.
    let label =
        CircuitEdit::SetPins { component: first.id, pins: [("1".into(), Some(PinUse::net("RX".into())))].into() };
    bench.change(vec![moved(Point::um(200_000, 20_320)), label]).unwrap();
    let onto = second.units[0].at + Point::um(0, 5_080);
    assert_eq!(would_join(bench.change(vec![moved(onto)])), ["RX", "SCL"]);
}

#[test]
fn a_net_that_has_two_names_already_can_be_changed_and_renamed() {
    let mut sample = Sample::new().with("R", &["R1"]);
    let at = sample.circuit.components[0].units[0].frame().point(sample.symbol("R").units[0].pins[0].at);
    let label = |net: &str, at: Point| Arc::new(Label { id: LabelId::new(), net: net.into(), at, turn: Turn::None });
    let page = sample.page();
    page.labels.extend([label("SDA", at), label("DATA", at), label("SCL", at + Point::um(50_800, 0))]);
    let mut bench = Bench::new(sample);
    assert_eq!(bench.state.circuits[&bench.circuit().id].netlist.meetings.len(), 1);
    let value = |bench: &Bench| {
        let component = &bench.circuit().components[0];
        let mut details = component.details();
        details.value = "10k".into();
        CircuitEdit::SetDetails { component: component.id, details }
    };
    let edit = value(&bench);
    bench.change(vec![edit]).unwrap();
    bench.change(vec![rename("DATA", "SERIAL", false)]).unwrap();
    assert_eq!(would_join(bench.change(vec![rename("SCL", "SDA", false)])), ["SCL", "SDA"]);
}
