mod common;

use std::{collections::BTreeMap, sync::Arc};

use allsmith_circuit_drafter::{DraftError, NewComponent};
use allsmith_doc_model::DocError;
use allsmith_electronics_model::*;

use common::*;

const R2_2: At = (76_200, 97_790);

fn name(net: &str) -> PinUse {
    PinUse::Net { net: net.into(), length: Length::from_um(2_540) }
}

/// Two amplifiers and their supply. Of the four supply pins, 4 and 5 lie on top of each other, like 8 and the hidden
/// 9. Pin 4 stands in both units, and 6 must stay unconnected.
fn stacked() -> Symbol {
    let mut symbol = testing::two_pins("Stacked", "X");
    let pin = |number: &str, name: &str, kind: PinKind, below: i64| Pin {
        number: number.into(),
        name: name.into(),
        kind,
        at: Point::um(0, 3_810 - 7_620 * below),
        turn: if below == 0 { Turn::ThreeQuarters } else { Turn::Quarter },
        ..symbol.units[0].pins[0].clone()
    };
    let (input, supply) = (PinKind::Input, PinKind::PowerInput);
    let mut hidden = pin("9", "V+", PinKind::Passive, 0);
    hidden.hidden = true;
    let mut first = symbol.units[0].clone();
    first.pins = vec![pin("4", "V-", supply, 1), pin("5", "V-", supply, 1), hidden, pin("8", "V+", supply, 0)];
    let mut second = first.clone();
    second.pins =
        vec![pin("4", "V-", supply, 1), pin("7", "~{IN}", input, 0), pin("6", "NC", PinKind::NotConnected, 0)];
    second.pins[2].at = Point::um(5_080, 3_810);
    symbol.units = vec![first, second];
    symbol
}

#[test]
fn t_draft_03_connecting_writes_the_name_at_each_pin() {
    let cases: [(&str, &[&str]); 4] = [
        ("by number", &["U1.3", "R1.1"]),
        ("by name", &["U1.SDA", "R1.1"]),
        ("whether large or small", &["u1.sda", "r1.1"]),
        ("one of them twice", &["U1.3", "R1.1", "U1.SDA"]),
    ];
    for (case, pins) in cases {
        let mut bench = Bench::new(sample());
        bench.change(&[connect("SDA", pins)]);
        let expected = |number: &str| BTreeMap::from([(number.to_owned(), name("SDA"))]);
        assert_eq!(bench.component("U1").pins, expected("3"), "{case}");
        assert_eq!(bench.component("R1").pins, expected("1"), "{case}");
        assert_eq!(bench.pins_on("SDA"), "R1.1 U1.3", "{case}");
        assert_eq!(bench.draft(&[connect("SDA", pins)]), Ok(vec![]), "{case}: once more changes nothing");
    }
}

#[test]
fn t_draft_03_components_of_the_same_change_can_be_connected() {
    let mut bench = Bench::empty();
    bench.change(&[add([part("Device:MCU")]), connect("SDA", &["U1.3"]), resistors(1), connect("SDA", &["R1.1"])]);
    assert_eq!((bench.written("U1"), bench.written("R1")), ("3: SDA".into(), "1: SDA".into()));
    assert_eq!(bench.pins_on("SDA"), "R1.1 U1.3");
}

#[test]
fn t_draft_03_a_pin_that_is_on_the_net_already_stays_as_it_is() {
    let mut bench = Bench::new(sample().connect("SDA", &[("U1", "3")]));
    let pin_3 = (17_780, 104_140);
    bench.page().wires = vec![wire(pin_3, (17_780, 120_650)), wire((17_780, 120_650), (50_800, 120_650))];
    bench.page().wires.push(wire((50_800, 120_650), R1_1));
    assert_eq!(bench.pins_on("SDA"), "R1.1 U1.3");
    assert_eq!(bench.draft(&[connect("SDA", &["R1.1", "U1.3"])]), Ok(vec![]));

    bench.change(&[connect("SDA", &["R1.1", "R2.1"])]);
    assert_eq!((bench.written("R1"), bench.written("R2")), (String::new(), "1: SDA".into()));

    let mut bench = Bench::new(sample().connect("SDA", &[("U1", "3")]));
    bench.page().wires = vec![wire(pin_3, (17_780, 120_650)), wire((17_780, 120_650), (50_800, 120_650))];
    bench.page().wires.push(wire((50_800, 120_650), R1_1));
    bench.change(&[connect("SCL", &["U1.3"]), connect("SDA", &["R1.1"])]);
    assert_eq!(bench.written("R1"), "1: SDA", "the name that kept it on the net is gone");
}

#[test]
fn t_draft_03_a_new_name_replaces_what_stood_there() {
    let mut bench = Bench::new(sample().connect("SCL", &[("R1", "1"), ("R1", "2")]));
    let circuit = Arc::make_mut(&mut bench.project.circuits[0]);
    Arc::make_mut(&mut circuit.components[2]).pins.insert("1".into(), PinUse::Unused);
    bench.change(&[connect("SDA", &["R1.1", "R2.1"])]);
    assert_eq!((bench.written("R1"), bench.written("R2")), ("1: SDA, 2: SCL".into(), "1: SDA".into()));
    bench.change(&[connect("A", &["R1.1"]), connect("B", &["R1.1"]), disconnect(&["R1.2"])]);
    assert_eq!(bench.written("R1"), "1: B", "the last step counts");
}

#[test]
fn t_draft_03_pins_on_top_of_each_other_are_one_place() {
    let mut bench = Bench::empty();
    bench.library.symbols.push(stacked());
    bench.change(&[add([part("Device:Stacked")]), connect("GND", &["X1.V-"]), connect("VCC", &["X1.V+"])]);
    assert_eq!(bench.written("X1"), "4: GND, 8: VCC", "at the visible pin, although the hidden one comes first");
    assert_eq!((bench.pins_on("GND"), bench.pins_on("VCC")), ("X1.4 X1.5".into(), "X1.8 X1.9".into()));
    assert_eq!(bench.draft(&[connect("GND", &["X1.4", "X1.5"]), connect("VCC", &["X1.9", "X1.8"])]), Ok(vec![]));

    bench.change(&[connect("VDD", &["X1.9"]), disconnect(&["X1.5"])]);
    assert_eq!(bench.written("X1"), "9: VDD");
    assert_eq!((bench.pins_on("GND"), bench.pins_on("VDD")), (String::new(), "X1.8 X1.9".into()));
}

#[test]
fn names_count_as_written_before_they_are_read_kindly() {
    let mut bench = Bench::empty();
    let mut symbol = stacked();
    symbol.units[1].pins[2].kind = PinKind::Input;
    let names = [("4", "5"), ("7", "~{RESET}"), ("6", "reset")];
    for (number, name) in names {
        symbol.units[1].pins.iter_mut().filter(|pin| pin.number == number).for_each(|pin| pin.name = name.into());
    }
    bench.library.symbols.push(symbol);
    bench.change(&[add([part("Device:Stacked")])]);
    let cases = [
        ("X1.reset", Ok("6: N")),
        ("X1.~{RESET}", Ok("7: N")),
        ("X1.RESET", Err(vec!["7", "6"])),
        ("X1.5", Ok("5: N")),
        ("X1.v-", Ok("4: N")),
    ];
    for (pin, expected) in cases {
        let mut bench = Bench { project: bench.project.clone(), library: Library::default() };
        match expected {
            Ok(expected) => {
                bench.change(&[connect("N", &[pin])]);
                assert_eq!(bench.written("X1"), expected, "{pin}");
            }
            Err(numbers) => {
                let numbers = numbers.into_iter().map(str::to_owned).collect();
                let expected = DraftError::AmbiguousPin { pin: pin.into(), numbers };
                assert_eq!(bench.draft(&[connect("N", &[pin])]), Err(expected), "{pin}");
            }
        }
    }
}

#[test]
fn t_draft_04_unknown_and_ambiguous_pins_are_refused() {
    let bench = Bench::new(sample());
    let missing = |what, id: &str| DraftError::Refused(DocError::NotFound { what, id: id.into() });
    let ambiguous = |pin: &str| DraftError::AmbiguousPin { pin: pin.into(), numbers: vec!["2".into(), "5".into()] };
    let cases = [
        ("U9.1", missing("component", "U9")),
        (".1", missing("component", "")),
        ("U1.77", missing("pin", "U1.77")),
        ("U1.MISO", missing("pin", "U1.MISO")),
        ("R1.", missing("pin", "R1.")),
        ("R1.~{}", missing("pin", "R1.~{}")),
        ("U1.GND", ambiguous("U1.GND")),
        ("u1.gnd", ambiguous("u1.gnd")),
    ];
    for (pin, expected) in cases {
        for step in [connect("SDA", &["U1.3", pin]), disconnect(&["U1.3", pin])] {
            assert_eq!(bench.draft(&[resistors(1), step]), Err(expected.clone()), "{pin}");
        }
    }
    assert_eq!(ambiguous("U1.GND").to_string(), "U1.GND could be any of the pins 2, 5");
}

#[test]
fn hidden_supply_pins_belong_to_the_net_of_their_name() {
    let mut bench = Bench::empty();
    let mut symbol = stacked();
    let pin = &mut symbol.units[0].pins[3];
    (pin.hidden, pin.name) = (true, "VCC".into());
    symbol.units[0].pins.remove(2);
    bench.library.symbols.push(symbol);
    bench.change(&[add([part("Device:Stacked")]), connect("VCC", &["X1.8"])]);
    assert_eq!((bench.written("X1"), bench.pins_on("VCC")), (String::new(), "X1.8".into()));
    let reason = "X1.8 is a hidden supply pin, which always belongs to VCC";
    assert_eq!(bench.draft(&[disconnect(&["X1.8"])]), Err(refused("edits[0].pins[0]", reason)));
}

#[test]
fn a_pin_that_must_stay_unconnected_is_refused() {
    let mut bench = Bench::empty();
    bench.library.symbols.push(stacked());
    bench.change(&[add([part("Device:Stacked")])]);
    let reason = "X1.NC is a pin that must stay unconnected";
    assert_eq!(bench.draft(&[connect("SDA", &["X1.IN", "X1.NC"])]), Err(refused("edits[0].pins[1]", reason)));

    let end = bench.component("X1").units[1].at + Point::um(5_080, 3_810);
    let drawn = Wire { id: WireId::new(), from: end, to: end + Point::um(0, 5_080) };
    bench.page().wires.push(Arc::new(drawn));
    assert_eq!(bench.draft(&[disconnect(&["X1.NC"])]), Ok(vec![]), "a wire does not connect it either");
}

/// The wire of a name connects whatever its end touches, and nothing else may be connected along with the pin.
#[test]
fn the_wire_of_a_name_ends_where_nothing_else_is() {
    let across = |y: i64| wire((45_720, y), (55_880, y));
    let ends_at = |y: i64| wire((45_720, y), (50_800, y));
    let cases = [
        ("nothing", vec![], Some(2_540)),
        ("a crossing nearer than its end", vec![across(106_680)], Some(2_540)),
        ("a wire where it would end", vec![across(107_950)], Some(1_270)),
        ("wires where the first two would end", vec![across(107_950), across(106_680)], Some(3_810)),
        ("the end of a wire in between", vec![ends_at(106_680)], Some(635)),
        ("its own wire", vec![wire(R1_1, (50_800, 120_650))], Some(2_540)),
        ("the end of a wire right in front", vec![ends_at(105_500)], None),
    ];
    for (case, wires, expected) in cases {
        let mut bench = Bench::new(sample());
        bench.page().wires = wires;
        let steps = [connect("SDA", &["R1.1"])];
        let Some(length) = expected else {
            let reason = "there is no room for a name at R1.1";
            assert_eq!(bench.draft(&steps), Err(refused("edits[0].pins[0]", reason)), "{case}");
            continue;
        };
        bench.change(&steps);
        let expected = PinUse::Net { net: "SDA".into(), length: Length::from_um(length) };
        assert_eq!(bench.component("R1").pins.get("1"), Some(&expected), "{case}");
        let joined = bench.nets().net(&"SDA".into()).unwrap().wires.clone();
        let mut others = bench.circuit().pages[0].wires.iter().filter(|wire| wire.from != point(R1_1));
        assert!(others.all(|wire| !joined.contains(&wire.id)), "{case}: no other wire is on the net");
    }
}

#[test]
fn names_of_pins_that_face_each_other_do_not_meet() {
    let mut bench = Bench::empty();
    let at = |y| NewComponent { at: Some(Point::um(50_800, y)), ..part("Device:R") };
    let step = add([at(101_600), at(88_900)]);
    bench.change(&[step, connect("A", &["R1.2"]), connect("B", &["R2.1"])]);
    assert_eq!((bench.pins_on("A"), bench.pins_on("B")), ("R1.2".into(), "R2.1".into()));
    assert_eq!(bench.nets().meetings, vec![]);
}

#[test]
fn a_net_that_nobody_has_named_can_be_joined_by_the_name_it_shows() {
    let mut bench = Bench::new(sample());
    bench.page().wires = vec![wire(R1_2, (50_800, 90_170)), wire((50_800, 90_170), (76_200, 90_170))];
    bench.page().wires.push(wire((76_200, 90_170), R2_2));
    let net = "Net-(R1-Pad2)";
    assert_eq!(bench.pins_on(net), "R1.2 R2.2");
    assert_eq!(bench.draft(&[connect(net, &["R1.2", "R2.2"])]), Ok(vec![]), "they are on it already");
    bench.change(&[connect(net, &["U1.3", "U1.4"])]);
    assert_eq!(bench.pins_on(net), "R1.2 R2.2 U1.3 U1.4");
    assert_eq!((bench.written("R1"), bench.written("R2")), (format!("2: {net}"), String::new()));
}

#[test]
fn a_pin_is_not_left_open_any_more_once_another_joins_its_net() {
    let mut bench = Bench::new(sample());
    bench.change(&[leave_open(&["R1.2"])]);
    bench.draw([(R1_2, (50_800, 90_170))]);
    let net = "unconnected-(R1-Pad2)";
    bench.change(&[connect(net, &["U1.3"])]);
    assert_eq!((bench.pins_on(net), bench.written("R1")), ("R1.2 U1.3".into(), format!("2: {net}")));
}

#[test]
fn a_component_without_its_symbol_cannot_be_connected() {
    let mut bench = Bench::new(sample());
    let symbol = bench.component("U1").symbol;
    bench.project.symbols.retain(|known| known.id != symbol);
    let missing = DocError::NotFound { what: "symbol", id: symbol.to_string() };
    assert_eq!(bench.draft(&[connect("SDA", &["U1.3"])]), Err(DraftError::Refused(missing)));
}
