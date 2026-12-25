mod common;

use std::{collections::BTreeMap, sync::Arc};

use allsmith_electronics_model::*;

use common::*;

#[test]
fn disconnecting_takes_away_what_stands_at_the_pins() {
    let mut bench = Bench::new(sample().connect("SDA", &[("U1", "3"), ("R1", "1"), ("R1", "2")]));
    let circuit = Arc::make_mut(&mut bench.project.circuits[0]);
    Arc::make_mut(&mut circuit.components[2]).pins.insert("1".into(), PinUse::Unused);
    bench.change(&[disconnect(&["U1.SDA", "R1.1"])]);
    assert_eq!((bench.written("U1"), bench.written("R1")), (String::new(), "2: SDA".into()));
    assert_eq!(bench.draft(&[disconnect(&["U1.3", "R2.2"])]), Ok(vec![]), "they are free already");
    assert_eq!(bench.written("R2"), "1: unused");
    bench.change(&[disconnect(&["R2.1"])]);
    assert_eq!(bench.written("R2"), "", "it is not left open on purpose any more");
}

/// The name SDA stands at both pins of `R1`.
fn named() -> Bench {
    Bench::new(sample().connect("SDA", &[("R1", "1"), ("R1", "2")]))
}

fn with_wire(from: At, to: At) -> Bench {
    let mut bench = named();
    bench.page().wires.push(wire(from, to));
    bench
}

fn with_name_on_the_page() -> Bench {
    let mut bench = named();
    let label = Label { id: LabelId::new(), net: "SCL".into(), at: point(R1_1), turn: Turn::None };
    bench.page().labels.push(Arc::new(label));
    bench
}

fn with_supply_symbol() -> Bench {
    let mut bench = named();
    let symbol = bench.project.symbols.iter().find(|symbol| symbol.name == "GND").unwrap().id;
    let (at, turn) = (point(R1_1), Turn::None);
    let supply = Supply { id: SupplyId::new(), symbol, net: "GND".into(), at, turn, mirrored: false };
    bench.page().supplies.push(Arc::new(supply));
    bench
}

fn with_r3(at: At, pins: BTreeMap<String, PinUse>) -> Bench {
    let mut bench = named();
    let r2 = bench.component("R2").clone();
    let place = UnitPlace { at: point(at), ..r2.units[0] };
    let r3 = Component { id: ComponentId::new(), reference: "R3".into(), units: vec![place], pins, ..r2 };
    Arc::make_mut(&mut bench.project.circuits[0]).components.push(Arc::new(r3));
    bench
}

#[test]
fn a_pin_that_something_else_connects_cannot_be_freed() {
    let by_a_wire = "R1.1 is connected by a wire, which has to be deleted";
    let by_a_pin = "R1.1 touches R3.2, so one of the two has to be moved";
    let scl = BTreeMap::from([("2".to_owned(), PinUse::net("SCL".into()))]);
    let cases = [
        ("the end of a wire", with_wire(R1_1, (60_960, 105_410)), by_a_wire),
        ("the middle of a slanted wire", with_wire((45_720, 100_330), (55_880, 110_490)), by_a_wire),
        (
            "a name on the page",
            with_name_on_the_page(),
            "R1.1 touches the name SCL on the page, which has to be deleted",
        ),
        ("a supply symbol", with_supply_symbol(), "R1.1 touches the supply symbol GND, which has to be deleted"),
        ("another pin", with_r3((50_800, 109_220), BTreeMap::new()), by_a_pin),
        ("the wire of another name", with_r3((50_800, 111_760), scl), by_a_pin),
    ];
    for (case, bench, reason) in cases {
        assert_eq!(bench.draft(&[disconnect(&["R1.2", "R1.1"])]), Err(refused("edits[0].pins[1]", reason)), "{case}");
        assert!(bench.draft(&[disconnect(&["R1.2"])]).is_ok(), "{case}: the other pin is free");
    }
}
