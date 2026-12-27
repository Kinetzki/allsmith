use allsmith_deck_writer::write;
use allsmith_electronics_model::{Measurand, NetName, Place, Reading, TestSetup};
use allsmith_simulation_state::{Named, PinAt, Subject};

use crate::{at, at_rest, measurement, parts, rc, state, supply, voltage, with_values};

fn pin_at(pin: &str, net: Option<&str>) -> PinAt {
    PinAt { pin: pin.into(), net: net.map(NetName::new) }
}

fn asking(of: Measurand) -> TestSetup {
    TestSetup { measurements: vec![measurement(of, Reading::AtRest)], ..at_rest() }
}

#[test]
fn t_deck_10_a_net_can_be_meant_by_one_of_its_pins() {
    let setup = asking(Measurand::Voltage { plus: Place::Pin("c1.1".into()), minus: Some(at("VIN")) });
    let deck = write(&state(&rc()), &setup).unwrap();
    assert_eq!(deck.asked[0].subject, Subject::Voltage { plus: "OUT".into(), minus: "VIN".into() });
    let deck = write(&state(&rc()), &asking(voltage(at("OUT")))).unwrap();
    assert_eq!(deck.asked[0].subject, Subject::Voltage { plus: "OUT".into(), minus: "GND".into() });
}

#[test]
fn the_current_into_a_pin_goes_through_a_source_without_a_voltage() {
    let setup = TestSetup { currents: vec!["r1.1".into(), "C1.2".into()], ..asking(Measurand::Current("R1.1".into())) };
    let deck = write(&state(&rc()), &setup).unwrap();
    let expected = [
        "* allsmith",
        "vp1 n2 p1 dc 0",
        "r1 p1 n1 1e3",
        "vp2 0 p2 dc 0",
        "c2 n1 p2 1e-6",
        "v1 n2 0 dc 5e0",
        ".temp 2.7e1",
        ".save v(n1)",
        ".save v(n2)",
        ".save i(vp1)",
        ".save i(vp2)",
        ".op",
        ".end",
    ];
    assert_eq!(deck.text.lines().collect::<Vec<_>>(), expected);
    assert_eq!(deck.names.pins, ["R1.1", "C1.2"], "as the circuit writes them, and each only once");
    assert_eq!(deck.names.find("p2"), Some(Named::Pin("C1.2")));
    assert_eq!(deck.asked[0].subject, Subject::Current(pin_at("R1.1", Some("VIN"))));
}

#[test]
fn power_needs_the_currents_of_all_pins() {
    let deck = write(&state(&rc()), &asking(Measurand::Power("R1".into()))).unwrap();
    assert_eq!(deck.asked[0].subject, Subject::Power(vec![pin_at("R1.1", Some("VIN")), pin_at("R1.2", Some("OUT"))]));
    assert!(deck.text.contains("\nvp1 n2 p1 dc 0\nvp2 n1 p2 dc 0\nr1 p1 p2 1e3\n"));
}

#[test]
fn a_part_that_nothing_flows_through_has_a_current_of_0() {
    let sample = parts().with("R", &["R1", "R2"]).connect("VIN", &[("R1", "1"), ("R2", "1")]);
    let sample = with_values(sample.connect("GND", &[("R1", "2")]), &[("R1", "1k"), ("R2", "1k")]);
    let deck = write(&state(&sample), &asking(Measurand::Power("R2".into()))).unwrap();
    assert_eq!(deck.asked[0].subject, Subject::Power(vec![pin_at("R2.1", Some("VIN")), pin_at("R2.2", None)]));
    assert!(deck.text.contains("\nvp1 p1 0 dc 0\nvp2 p2 0 dc 0\n"), "{}", deck.text);
    assert_eq!(deck.names.components, ["R1"]);
}

#[test]
fn nothing_is_recorded_for_a_component_that_is_not_simulated() {
    let sample = rc().with("MCU", &["U1"]).with("Conn", &["J1"]).connect("OUT", &[("U1", "3"), ("J1", "1")]);
    let of = [Measurand::Current("U1.3".into()), Measurand::Current("J1.1".into()), Measurand::Power("U1".into())];
    let measurements =
        of.into_iter().map(|of| measurement(of, Reading::AtRest)).enumerate().map(|(index, mut asked)| {
            asked.name = format!("{index}");
            asked
        });
    let setup = TestSetup {
        sources: vec![supply("VIN", 5.0)],
        currents: vec!["U1.3".into()],
        measurements: measurements.collect(),
        ..at_rest()
    };
    let deck = write(&state(&sample), &setup).unwrap();
    assert!(deck.asked.iter().all(|asked| asked.subject == Subject::NotSimulated));
    assert!(deck.names.pins.is_empty());
}
