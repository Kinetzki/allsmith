use std::{sync::Arc, time::Instant};

use allsmith_doc_checks::DocError;
use allsmith_electronics_model::{
    limits::MAX_COMPONENTS,
    testing::{Sample, every_circuit_item, supply},
    *,
};

fn edited(sample: &Sample, edits: &[CircuitEdit]) -> Result<Circuit, DocError> {
    let result = apply::edited_circuit(&sample.circuit, sample.catalog(), edits);
    result.inspect(|circuit| check::circuit(circuit).unwrap())
}

fn wrong_field<T: std::fmt::Debug>(result: Result<T, DocError>) -> String {
    match result.unwrap_err() {
        DocError::InvalidArgs { field, .. } => field,
        other => panic!("{other}"),
    }
}

fn references(circuit: &Circuit) -> Vec<&str> {
    circuit.components.iter().map(|component| component.reference.as_str()).collect()
}

fn details(sample: &Sample, of: &str, change: impl FnOnce(&mut Details)) -> CircuitEdit {
    let component = sample.circuit.by_reference(of).unwrap();
    let mut details = component.details();
    change(&mut details);
    CircuitEdit::SetDetails { component: component.id, details }
}

fn renamed(sample: &Sample, of: &str, to: &str) -> CircuitEdit {
    details(sample, of, |details| details.reference = to.into())
}

fn deleted(components: Vec<ComponentId>) -> CircuitEdit {
    let (wires, labels, supplies, texts) = Default::default();
    CircuitEdit::Delete { components, wires, labels, supplies, texts }
}

fn drawn(page: PageId, wires: Vec<Wire>, labels: Vec<Label>, supplies: Vec<Supply>) -> CircuitEdit {
    CircuitEdit::Draw { page, wires, labels, supplies, texts: Vec::new() }
}

fn wire(from: Point, to: Point) -> Wire {
    Wire { id: WireId::new(), from, to }
}

fn label(net: &str, at: Point) -> Label {
    Label { id: LabelId::new(), net: net.into(), at, turn: Turn::None }
}

fn gnd(sample: &Sample, net: &str) -> Supply {
    let (at, turn, mirrored) = (Point::um(2540, 2540), Turn::None, false);
    Supply { id: SupplyId::new(), symbol: sample.symbol("GND").id, net: net.into(), at, turn, mirrored }
}

#[test]
fn t_elec_02_a_taken_reference_is_refused_however_it_is_used() {
    let sample = Sample::new().with("R", &["R1", "R2"]);
    let taken = |reference: &str| Err(DocError::ReferenceTaken { reference: reference.into() });
    let add = |reference: &str| CircuitEdit::AddComponent { component: sample.component("R", reference) };
    for reference in ["R1", "r1", " R1 "] {
        assert_eq!(edited(&sample, &[add(reference)]), taken(reference.trim()));
        assert_eq!(edited(&sample, &[renamed(&sample, "R2", reference)]), taken(reference.trim()));
    }
    let own = edited(&sample, &[renamed(&sample, "R1", "r1")]).unwrap();
    assert_eq!(references(&own), ["r1", "R2"], "its own reference is free for it");
}

#[test]
fn a_number_is_free_again_once_its_component_has_another_or_is_gone() {
    let sample = Sample::new().with("R", &["R1", "R2", "R3"]);
    let new = || CircuitEdit::AddComponent { component: sample.component("R", "") };
    let away = edited(&sample, &[renamed(&sample, "R2", "R9"), new(), new()]).unwrap();
    assert_eq!(references(&away), ["R1", "R9", "R3", "R2", "R4"]);
    let gone = edited(&sample, &[new(), deleted(vec![sample.id_of("R1")]), new()]).unwrap();
    assert_eq!(references(&gone), ["R2", "R3", "R4", "R1"]);
    let numbered =
        edited(&sample, &[renamed(&sample, "R3", ""), renamed(&sample, "R1", "R7"), renamed(&sample, "R2", " ")]);
    assert_eq!(references(&numbered.unwrap()), ["R7", "R1", "R4"], "none asks for the first free number");
}

#[test]
fn details_change_and_the_rest_of_a_component_stays() {
    let sample = Sample::new().with("R", &["R1"]).connect("SDA", &[("R1", "1")]);
    let edit = |change: &dyn Fn(&mut Details)| edited(&sample, &[details(&sample, "R1", change)]);
    let circuit = edit(&|details| {
        details.value = "10k".into();
        details.footprint = Some(sample.footprint("Pins_1x02").id);
        details.fitted = false;
        details.fields.insert("Manufacturer".into(), "Yageo".into());
    });
    let (circuit, before) = (circuit.unwrap(), &sample.circuit.components[0]);
    let after = &circuit.components[0];
    assert_eq!((after.value.as_str(), after.fitted), ("10k", false));
    assert_eq!((&after.pins, &after.units, after.symbol), (&before.pins, &before.units, before.symbol));

    let unknown = edit(&|details| details.footprint = Some(FootprintId::new()));
    assert!(matches!(unknown, Err(DocError::NotFound { what: "footprint", .. })));
    let long = edit(&|details| details.value = "x".repeat(2_000));
    assert_eq!(wrong_field(long), "edits[0].details.value");

    let mut lost = sample.clone();
    lost.footprints.clear();
    let edit = details(&lost, "R1", |details| details.value = "10k".into());
    assert!(edited(&lost, &[edit]).is_ok(), "a footprint that the project has lost may stay");
}

#[test]
fn units_stand_where_they_are_put() {
    let sample = Sample::new().with("R", &["R1"]);
    let place = |change: &dyn Fn(&mut UnitPlace)| {
        let component = &sample.circuit.components[0];
        let mut unit = component.units[0];
        change(&mut unit);
        edited(&sample, &[CircuitEdit::SetUnits { component: component.id, units: vec![unit] }])
    };
    let at = Point::um(50_800, 50_800);
    let circuit = place(&|unit| (unit.at, unit.turn, unit.mirrored) = (at, Turn::Quarter, true)).unwrap();
    assert_eq!(circuit.components[0].units[0].at, at);
    assert_eq!(wrong_field(place(&|unit| unit.page = PageId::new())), "edits[0].units[0].page");
    assert_eq!(wrong_field(place(&|unit| unit.unit = 2)), "edits[0].units");
    assert_eq!(wrong_field(place(&|unit| unit.at = Point::um(3_000_000, 0))), "edits[0].units[0].at");
    let none = CircuitEdit::SetUnits { component: sample.id_of("R1"), units: Vec::new() };
    assert!(edited(&sample, &[none]).unwrap().components[0].units.is_empty());
}

#[test]
fn what_is_drawn_again_takes_the_place_of_the_old() {
    let mut sample = Sample::new();
    let first = sample.circuit.pages[0].id;
    let (line, name) = (wire(Point::ORIGIN, Point::um(2540, 0)), label("SDA", Point::ORIGIN));
    let other = wire(Point::ORIGIN, Point::um(0, 2540));
    let supplies = vec![gnd(&sample, "GND")];
    sample.circuit = edited(&sample, &[drawn(first, vec![line, other], vec![name.clone()], supplies)]).unwrap();
    assert_eq!(sample.circuit.pages[0].wires.len(), 2);

    let longer = Wire { to: Point::um(5080, 0), ..line };
    let circuit = edited(&sample, &[drawn(first, vec![longer], Vec::new(), Vec::new())]).unwrap();
    assert_eq!(circuit.pages[0].wires.iter().map(|wire| **wire).collect::<Vec<_>>(), [longer, other]);

    let second = Page::new(PageId::new(), "Page 2");
    let moved = [CircuitEdit::AddPage { page: second.clone() }, drawn(second.id, vec![line], vec![name], Vec::new())];
    let circuit = edited(&sample, &moved).unwrap();
    let counts = circuit.pages.iter().map(|page| (page.wires.len(), page.labels.len(), page.supplies.len()));
    assert_eq!(counts.collect::<Vec<_>>(), [(1, 0, 1), (1, 1, 0)]);
}

#[test]
fn what_cannot_stand_on_a_page_is_refused_with_its_place_in_the_edit() {
    let sample = Sample::new();
    let page = sample.circuit.pages[0].id;
    let refused = |edit: CircuitEdit| edited(&sample, &[edit]);
    let line = wire(Point::ORIGIN, Point::um(2540, 0));
    let far = wire(Point::ORIGIN, Point::um(3_000_000, 0));
    assert_eq!(wrong_field(refused(drawn(page, vec![line, far], vec![], vec![]))), "edits[0].wires[1].to");
    assert_eq!(wrong_field(refused(drawn(page, vec![line, line], vec![], vec![]))), "edits[0].wires[1].id");
    let nameless = label(" ", Point::ORIGIN);
    assert_eq!(wrong_field(refused(drawn(page, vec![], vec![nameless], vec![]))), "edits[0].labels[0].net");
    let resistor = Supply { symbol: sample.symbol("R").id, ..gnd(&sample, "GND") };
    assert_eq!(wrong_field(refused(drawn(page, vec![], vec![], vec![resistor]))), "edits[0].supplies[0].symbol");
    let unknown = Supply { symbol: SymbolId::new(), ..gnd(&sample, "GND") };
    assert!(matches!(refused(drawn(page, vec![], vec![], vec![unknown])), Err(DocError::NotFound { .. })));
    let nowhere = drawn(PageId::new(), vec![line], vec![], vec![]);
    assert!(matches!(refused(nowhere), Err(DocError::NotFound { what: "page", .. })));
}

#[test]
fn a_deleted_component_takes_its_names_along_and_leaves_drawn_wires() {
    let sample = every_circuit_item();
    let page = &sample.circuit.pages[1];
    let names_at_pins =
        |circuit: &Circuit| circuit.components.iter().map(|component| component.pins.len()).sum::<usize>();
    let circuit = edited(&sample, &[deleted(vec![sample.id_of("U1"), sample.id_of("R1")])]).unwrap();
    assert_eq!(references(&circuit), ["r_2"]);
    assert_eq!((names_at_pins(&sample.circuit), names_at_pins(&circuit)), (3, 1));
    assert_eq!(circuit.pages, sample.circuit.pages);

    let all = CircuitEdit::Delete {
        components: Vec::new(),
        wires: vec![page.wires[0].id],
        labels: vec![page.labels[0].id],
        supplies: vec![page.supplies[0].id],
        texts: vec![page.texts[0].id],
    };
    let circuit = edited(&sample, &[all]).unwrap();
    assert_eq!(*circuit.pages[1], Page { id: page.id, ..Page::new(page.id, page.name.clone()) });
    let twice = edited(&sample, &[deleted(vec![sample.id_of("R1")]), deleted(vec![sample.id_of("R1")])]);
    assert!(matches!(twice, Err(DocError::NotFound { what: "component", .. })));
}

#[test]
fn a_page_goes_with_all_that_stands_only_there() {
    let mut sample = Sample::new().with("R", &["R1", "R2"]);
    let second = Page::new(PageId::new(), "Page 2");
    let mut logic = Symbol::clone(sample.symbol("R"));
    (logic.id, logic.prefix) = (SymbolId::new(), "U".into());
    logic.units.push(logic.units[0].clone());
    sample.symbols.push(Arc::new(Symbol { name: "Gate".into(), ..logic }));
    sample = sample.with("Gate", &["U1"]);
    let first = sample.circuit.pages[0].id;
    let gate = Arc::make_mut(&mut sample.circuit.components[2]);
    gate.units.push(UnitPlace { unit: 2, page: second.id, ..gate.units[0] });
    sample.circuit.pages.push(Arc::new(second.clone()));

    let circuit = edited(&sample, &[CircuitEdit::DeletePage { page: first }]).unwrap();
    assert_eq!(references(&circuit), ["U1"]);
    assert_eq!(circuit.components[0].units.iter().map(|unit| unit.unit).collect::<Vec<_>>(), [2]);
    let both = [first, second.id].map(|page| CircuitEdit::DeletePage { page });
    assert_eq!(wrong_field(edited(&sample, &both)), "edits[1].page");

    let size = Size::new(Length::from_um(420_000), Length::from_um(297_000));
    let set = |name: &str| [CircuitEdit::SetPage { page: first, name: name.into(), size }];
    let circuit = edited(&sample, &set(" Power ")).unwrap();
    assert_eq!((circuit.pages[0].name.as_str(), circuit.pages[0].size), ("Power", size));
    assert_eq!(wrong_field(edited(&sample, &set(""))), "edits[0].name");
}

/// SDA at two pins, a label and a supply symbol, and SCL at a pin.
fn with_nets() -> Sample {
    let mut sample = Sample::new().with("R", &["R1", "R2"]).with("MCU", &["U1"]);
    sample = sample.connect("SDA", &[("R1", "1"), ("U1", "3")]).connect("SCL", &[("R2", "1")]);
    let named = gnd(&sample, "SDA");
    let page = sample.page();
    page.labels.push(Arc::new(label("SDA", Point::ORIGIN)));
    page.labels.push(Arc::new(label("SDA", Point::um(0, 2540))));
    page.supplies.push(Arc::new(named));
    sample
}

fn count(circuit: &Circuit, net: &str) -> usize {
    let text = serde_json::to_string(circuit).unwrap();
    text.matches(&format!("\"net\":\"{net}\"")).count()
}

#[test]
fn t_elec_11_a_name_is_changed_at_one_place_or_everywhere() {
    let sample = with_nets();
    assert_eq!(["SDA", "SCL", "DATA"].map(|net| count(&sample.circuit, net)), [5, 1, 0]);
    let page = sample.circuit.pages[0].clone();
    let one = [
        CircuitEdit::SetPins {
            component: sample.id_of("R1"),
            pins: [("1".to_owned(), Some(PinUse::net("DATA".into())))].into(),
        },
        drawn(page.id, vec![], vec![Label { net: "DATA".into(), ..(*page.labels[0]).clone() }], vec![]),
        drawn(page.id, vec![], vec![], vec![Supply { net: "DATA".into(), ..(*page.supplies[0]).clone() }]),
    ];
    for edit in one {
        let circuit = edited(&sample, &[edit]).unwrap();
        assert_eq!(["SDA", "DATA"].map(|net| count(&circuit, net)), [4, 1]);
    }
    let rename = |from: &str, to: &str| CircuitEdit::RenameNet { from: from.into(), to: to.into(), joins: false };
    let circuit = edited(&sample, &[rename("SDA", "DATA")]).unwrap();
    assert_eq!(["SDA", "SCL", "DATA"].map(|net| count(&circuit, net)), [0, 1, 5]);
    assert!(Arc::ptr_eq(&circuit.components[1], &sample.circuit.components[1]));
    assert!(matches!(edited(&sample, &[rename("RX", "DATA")]), Err(DocError::NotFound { what: "net", .. })));
    assert_eq!(wrong_field(edited(&sample, &[rename("SDA", " ")])), "edits[0].to");
}

#[test]
fn a_net_gets_the_name_of_another_only_when_both_are_to_become_one() {
    let sample = with_nets();
    let rename = |joins: bool| [CircuitEdit::RenameNet { from: "SCL".into(), to: "SDA".into(), joins }];
    assert_eq!(edited(&sample, &rename(false)), Err(DocError::NetsWouldJoin { names: ["SCL".into(), "SDA".into()] }));
    assert_eq!(count(&edited(&sample, &rename(true)).unwrap(), "SDA"), 6);
}

#[test]
fn a_net_keeps_its_name_as_long_as_hidden_supply_pins_have_it() {
    let mut sample = Sample::new().with("R", &["R1"]).connect("VCC", &[("R1", "1")]);
    let mut logic = Symbol { kind: SymbolKind::Part, name: "Gate".into(), prefix: "U".into(), ..supply("VCC") };
    logic.units[0].pins[0].hidden = true;
    sample.symbols.push(Arc::new(logic));
    let rename = |from: &str, to: &str, joins| CircuitEdit::RenameNet { from: from.into(), to: to.into(), joins };
    assert!(edited(&sample, &[rename("VCC", "+5V", false)]).is_ok());
    sample = sample.with("Gate", &["U1"]).connect("+5V", &[("R1", "2")]);
    assert_eq!(wrong_field(edited(&sample, &[rename("VCC", "+3V3", false)])), "edits[0].from");
    assert!(matches!(edited(&sample, &[rename("+5V", "VCC", false)]), Err(DocError::NetsWouldJoin { .. })));
    assert_eq!(count(&edited(&sample, &[rename("+5V", "VCC", true)]).unwrap(), "VCC"), 2);
}

#[test]
fn a_change_can_bring_in_as_many_components_as_a_circuit_holds() {
    let sample = Sample::new();
    let new = || CircuitEdit::AddComponent { component: sample.component("R", "") };
    let edits: Vec<CircuitEdit> = (0..MAX_COMPONENTS).map(|_| new()).collect();
    let started = Instant::now();
    let circuit = apply::edited_circuit(&sample.circuit, sample.catalog(), &edits).unwrap();
    assert!(started.elapsed().as_secs() < 1, "it took {:?}", started.elapsed());
    assert_eq!(circuit.components[MAX_COMPONENTS - 1].reference, format!("R{MAX_COMPONENTS}"));
}
