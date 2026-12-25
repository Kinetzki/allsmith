//! Pages, wires, names, supply symbols and texts.

mod common;

use std::{slice, sync::Arc};

use allsmith_circuit_drafter::{CircuitStep, DraftError, NewLabel, NewSupply, NewText};
use allsmith_doc_model::{Command, DocError};
use allsmith_electronics_model::*;

use common::*;

const A4: Size = Size::new(Length::from_um(297_000), Length::from_um(210_000));
const A3: Size = Size::new(Length::from_um(420_000), Length::from_um(297_000));

fn add_page(name: Option<&str>, size: Option<Size>) -> CircuitStep {
    CircuitStep::AddPage { name: name.map(str::to_owned), size }
}

fn change_page(page: PageId, name: Option<&str>, size: Option<Size>) -> CircuitStep {
    CircuitStep::ChangePage { page, name: name.map(str::to_owned), size }
}

fn pages(bench: &Bench) -> Vec<(&str, Size)> {
    bench.circuit().pages.iter().map(|page| (page.name.as_str(), page.size)).collect()
}

#[test]
fn a_page_is_added_and_changed() {
    let mut bench = Bench::empty();
    bench.change(&[add_page(None, None), add_page(Some(" Sensors "), Some(A3)), add_page(None, None)]);
    assert_eq!(pages(&bench), [("Page 1", A4), ("Page 2", A4), ("Sensors", A3), ("Page 4", A3)]);

    let [first, .., last] = &bench.circuit().pages[..] else { panic!("there are four pages") };
    let (first, last) = (first.id, last.id);
    bench.change(&[change_page(first, Some("Power"), None), change_page(last, None, Some(A4))]);
    assert_eq!(pages(&bench), [("Power", A4), ("Page 2", A4), ("Sensors", A3), ("Page 4", A4)]);
    let same = [change_page(first, None, None), change_page(first, Some("Power"), Some(A4))];
    assert_eq!(bench.draft(&same), Ok(vec![]), "it is so already");
}

#[test]
fn a_page_needs_a_name_and_a_size() {
    let bench = Bench::empty();
    let (page, flat) = (bench.first_page().id, Size::new(Length::from_um(297_000), Length::ZERO));
    let size = "must be above 0 and at most 2000 mm";
    let cases = [
        (add_page(Some(" "), None), "edits[0].name", "must not be empty"),
        (add_page(None, Some(flat)), "edits[0].size", size),
        (change_page(page, Some(""), None), "edits[0].name", "must not be empty"),
        (change_page(page, None, Some(flat)), "edits[0].size", size),
        (change_page(PageId::new(), None, None), "edits[0].page", "is not a page of this circuit"),
        (CircuitStep::DeletePage { page }, "edits[0].page", "is the only one of its circuit"),
        (CircuitStep::DeletePage { page: PageId::new() }, "edits[0].page", "is not a page of this circuit"),
    ];
    for (step, field, reason) in cases {
        assert_eq!(bench.draft(slice::from_ref(&step)), Err(refused(field, reason)), "{step:?}");
    }
}

#[test]
fn a_page_goes_with_everything_on_it() {
    let mut bench = Bench::new(sample().connect("SDA", &[("R1", "1"), ("R2", "1")]));
    bench.change(&[add_page(None, None)]);
    let second = bench.circuit().pages[1].id;
    let on_second = CircuitStep::Place {
        component: "R2".into(),
        unit: 1,
        page: Some(second),
        at: None,
        turn: None,
        mirrored: None,
    };
    bench.change(&[on_second, CircuitStep::AddWires { page: second, wires: vec![vec![point(R1_1), point((0, 0))]] }]);
    let first = bench.first_page().id;
    bench.change(&[CircuitStep::DeletePage { page: first }]);
    assert_eq!(pages(&bench), [("Page 2", A4)]);
    assert_eq!(bench.circuit().components.iter().map(|it| it.reference.as_str()).collect::<Vec<_>>(), ["R2"]);
    assert_eq!((bench.wires().len(), bench.pins_on("SDA")), (1, "R2.1".into()));
}

fn add_wires(bench: &Bench, wires: &[&[At]]) -> CircuitStep {
    let wires = wires.iter().map(|run| run.iter().copied().map(point).collect()).collect();
    CircuitStep::AddWires { page: bench.first_page().id, wires }
}

#[test]
fn wires_run_from_point_to_point() {
    let mut bench = Bench::new(sample());
    let over: &[At] = &[R1_1, (50_800, 120_650), (50_800, 120_650), (76_200, 120_650), (76_200, 105_410)];
    bench.change(&[add_wires(&bench, &[over, &[(0, 0), (12_700, 10_160)]])]);
    let once = [over[0], over[1], over[3], over[4]];
    let expected = run(&once).chain([((0, 0), (12_700, 10_160))]);
    assert_eq!(bench.wires(), ordered(expected), "a point that comes twice makes no wire");
    assert_eq!(bench.connected().values().filter(|pins| pins.len() == 2).count(), 1);

    let far = (3_000_000, 0);
    let limit = "must be within 2000 mm of the origin";
    let short = "must lead from one point to another";
    let cases: [(&[&[At]], &str, &str); 6] = [
        (&[], "edits[0].wires", "must not be empty"),
        (&[&[]], "edits[0].wires[0]", short),
        (&[over, &[R1_1]], "edits[0].wires[1]", short),
        (&[&[R1_1, R1_1]], "edits[0].wires[0]", short),
        (&[over, &[far, R1_1]], "edits[0].wires[1][0]", limit),
        (&[&[R1_1, R1_1, (0, 0), far]], "edits[0].wires[0][3]", limit),
    ];
    for (wires, field, reason) in cases {
        assert_eq!(bench.draft(&[add_wires(&bench, wires)]), Err(refused(field, reason)), "{wires:?}");
    }
    let elsewhere = CircuitStep::AddWires { page: PageId::new(), wires: vec![vec![point((0, 0)), point(R1_1)]] };
    assert_eq!(bench.draft(&[elsewhere]), Err(refused("edits[0].page", "is not a page of this circuit")));
}

fn add_label(bench: &Bench, net: &str, at: At) -> CircuitStep {
    let label = NewLabel { net: net.into(), at: point(at), turn: Turn::Quarter };
    CircuitStep::AddLabels { page: bench.first_page().id, labels: vec![label] }
}

#[test]
fn a_name_on_a_page_names_the_net_where_it_stands() {
    let mut bench = Bench::new(sample().connect("SDA", &[("U1", "3")]));
    bench.change(&[add_label(&bench, "SDA", R1_1)]);
    let label = &bench.first_page().labels[0];
    assert_eq!((label.at, label.turn, bench.pins_on("SDA")), (point(R1_1), Turn::Quarter, "R1.1 U1.3".into()));

    let cases = [
        (add_label(&bench, "", R1_1), "edits[0].labels[0].net", "must not be empty"),
        (add_label(&bench, "SDA", (0, 3_000_000)), "edits[0].labels[0].at", "must be within 2000 mm of the origin"),
        (
            CircuitStep::AddLabels { page: bench.first_page().id, labels: vec![] },
            "edits[0].labels",
            "must not be empty",
        ),
    ];
    for (step, field, reason) in cases {
        assert_eq!(bench.draft(slice::from_ref(&step)), Err(refused(field, reason)), "{step:?}");
    }
}

#[test]
fn a_name_that_nobody_gave_is_written_down_before_others_use_it() {
    let mut bench = Bench::new(sample());
    bench.draw(run(&[R1_1, (50_800, 120_650), (76_200, 120_650), (76_200, 105_410)]));
    let name = bench.connected().into_iter().find(|(_, pins)| pins.len() == 2).expect("a wire connects two pins").0;
    bench.change(&[add_label(&bench, &name, (17_780, 104_140))]);
    assert_eq!(bench.written("R1"), format!("1: {name}"));
    assert_eq!(bench.pins_on(&name), "R1.1 R2.1 U1.3");
}

fn add_supply(bench: &Bench, symbol: &str, net: Option<&str>, at: At) -> CircuitStep {
    let symbol = symbol.parse().expect("the name has a library");
    let supply = NewSupply { symbol, net: net.map(Into::into), at: point(at), turn: Turn::Half, mirrored: true };
    CircuitStep::AddSupplies { page: bench.first_page().id, supplies: vec![supply] }
}

#[test]
fn a_supply_symbol_names_the_net_that_it_is_made_for() {
    let mut bench = Bench::empty();
    bench.change(&[resistors(1)]);
    let [first, second] = ["R1.1", "R1.2"].map(|pin| bench.end(pin));
    let steps =
        [add_supply(&bench, "Device:+3V3", None, first), add_supply(&bench, "Device:GND", Some("AGND"), second)];
    let commands = bench.change(&steps);
    assert_eq!((bench.pins_on("+3V3"), bench.pins_on("AGND")), ("R1.1".into(), "R1.2".into()));
    let supply = &bench.first_page().supplies[0];
    assert_eq!((supply.at, supply.turn, supply.mirrored), (point(first), Turn::Half, true));
    let copied = commands.iter().filter(|command| matches!(command, Command::AddSymbol { .. })).count();
    assert_eq!(copied, 2, "both symbols are new in the project");

    let missing = add_supply(&bench, "Device:VEE", None, first);
    assert_eq!(bench.draft(&[missing]), Err(DraftError::Parts("no symbol Device:VEE".into())));
    let part = add_supply(&bench, "Device:R", None, first);
    assert_eq!(bench.draft(&[part]), Err(refused("edits[0].supplies[0].symbol", "is not a supply symbol")));
}

#[test]
fn a_text_begins_at_its_place() {
    let mut bench = Bench::empty();
    let page = bench.first_page().id;
    let new = |text: &str, turn, size: Option<i64>| {
        let size = size.map(Length::from_um);
        NewText { text: text.into(), at: point((20_320, 30_480)), turn, size }
    };
    let turns = [Turn::None, Turn::Quarter, Turn::Half, Turn::ThreeQuarters];
    let texts = turns.map(|turn| new("Power", turn, None)).into_iter().chain([new("Large", Turn::None, Some(5_080))]);
    bench.change(&[CircuitStep::AddTexts { page, texts: texts.collect() }]);
    let shown = bench.shown(page);
    let directions = [(1, 0), (0, 1), (-1, 0), (0, -1), (1, 0)];
    for (text, (x, y)) in bench.first_page().texts.iter().zip(directions) {
        let points = shown[&text.id.to_string()].iter().map(|point| *point - text.place.at);
        // Along the text, and to its left.
        let along: Vec<(i64, i64)> = points.map(|to| (to.x * x + to.y * y, to.y * x - to.x * y)).collect();
        let (start, half) = (along.iter().map(|it| it.0).min().unwrap(), along.iter().map(|it| it.1).max().unwrap());
        let height = text.place.style.size.height.nm();
        assert!((0..height).contains(&(start + height / 4)), "{:?} begins {start} nm behind its place", text.place);
        assert!(half > height / 4 && half < height, "{:?} stands beside its place", text.place);
        assert!(!text.place.angle.is_on_its_head(), "{:?} can be read", text.place);
    }
    let size = |index: usize| bench.first_page().texts[index].place.style.size.height;
    assert_eq!((size(0), size(4)), (TextStyle::PAGE.size.height, Length::from_um(5_080)));

    let cases = [
        (new("", Turn::None, Some(0)), "edits[0].texts[0].size", "must be above 0 and at most 1000 mm"),
        (new(&"k".repeat(1001), Turn::None, None), "edits[0].texts[0].text", "must be at most 1000 characters"),
    ];
    for (text, field, reason) in cases {
        let step = CircuitStep::AddTexts { page, texts: vec![text] };
        assert_eq!(bench.draft(&[step]), Err(refused(field, reason)));
    }
}

#[test]
fn whatever_stands_on_a_page_can_be_deleted() {
    let mut bench = Bench::new(sample().connect("SDA", &[("R1", "1"), ("R2", "1")]));
    bench.draw([(R1_1, (60_960, 105_410))]);
    let label = Label { id: LabelId::new(), net: "SCL".into(), at: point((17_780, 101_600)), turn: Turn::None };
    let names = [bench.wire_between(R1_1, (60_960, 105_410)), format!("label:{}", label.id)];
    bench.page().labels = vec![Arc::new(label)];
    let unit = format!("unit:{}:1", bench.component("U1").id);
    bench.change(&[delete(&[&names[0], &names[1], "r2", &unit])]);
    assert_eq!((bench.wires(), bench.first_page().labels.len()), (vec![], 0));
    assert_eq!(bench.circuit().components.iter().map(|it| it.reference.as_str()).collect::<Vec<_>>(), ["R1"]);
    assert_eq!(bench.pins_on("SDA"), "R1.1");
}

#[test]
fn t_elec_05_a_component_takes_the_names_at_its_pins_along_but_no_wires() {
    let mut bench = Bench::new(sample().connect("SDA", &[("R1", "1"), ("U1", "3")]));
    let wires = [((50_800, 97_790), (50_800, 90_170)), ((50_800, 90_170), (76_200, 90_170))];
    bench.draw(wires);
    let id = bench.component("R2").id.to_string();
    bench.change(&[CircuitStep::DeleteComponents { components: vec!["R1".into(), id] }]);
    assert_eq!((bench.pins_on("SDA"), bench.wires()), ("U1.3".into(), ordered(wires)));
    assert_eq!(bench.circuit().components.len(), 1);

    let missing = CircuitStep::DeleteComponents { components: vec!["U1".into(), "R1".into()] };
    let not_found = DocError::NotFound { what: "component", id: "R1".into() };
    assert_eq!(bench.draft(&[missing]), Err(DraftError::Refused(not_found)));
    let none = CircuitStep::DeleteComponents { components: vec![] };
    assert_eq!(bench.draft(&[none]), Err(refused("edits[0].components", "must not be empty")));
}
