//! What pins say about themselves (A182).

use allsmith_electronics_model::{Length, PinUse};

use super::support::{PROJECT, alone, left_out_of, sheet};

/// A name right at a pin stays a label, because our model has no wires of length 0 at pins.
#[test]
fn a_straight_wire_from_a_pin_to_a_name_goes_with_the_pin() {
    let named = |net: &str, steps: i64| Some(PinUse::Net { net: net.into(), length: Length::from_um(1270 * steps) });
    let one = || sheet(PROJECT).part("R", "R1", (20, 20));
    let cases = [
        ("a wire to a name", one().wire((22, 20), (25, 20)).label("A", (25, 20)), named("A", 3)),
        ("drawn the other way round", one().wire((25, 20), (22, 20)).global("A", (25, 20)), named("A", 3)),
        ("not outwards", one().wire((22, 20), (22, 24)).label("A", (22, 24)), None),
        ("back over the symbol", one().wire((22, 20), (19, 20)).label("A", (19, 20)), None),
        ("slanted", one().wire((22, 20), (25, 21)).label("A", (25, 21)), None),
        ("a name at the pin", one().label("A", (22, 20)), None),
        ("a wire that goes on", one().wire((22, 20), (28, 20)).label("A", (25, 20)), None),
        ("a wire in two pieces", one().wire((22, 20), (24, 20)).wire((24, 20), (25, 20)).label("A", (25, 20)), None),
        ("another wire", one().wire((22, 20), (25, 20)).wire((25, 20), (25, 24)).label("A", (25, 20)), None),
        ("another pin", one().wire((22, 20), (25, 20)).label("A", (25, 20)).part("R", "R2", (27, 20)), None),
        ("too long for our model", one().wire((22, 20), (822, 20)).label("A", (822, 20)), None),
    ];
    for (about, sheet, expected) in cases {
        let circuit = alone(sheet);
        let first = circuit.components.iter().find(|component| component.reference == "R1").unwrap();
        assert_eq!(first.pins.get("2"), expected.as_ref(), "{about}");
        let stays = usize::from(expected.is_none());
        assert_eq!(circuit.pages[0].labels.len(), stays, "{about}");
        assert_eq!(circuit.pages[0].wires.is_empty(), expected.is_some() || about == "a name at the pin", "{about}");
    }
    let turned = sheet(PROJECT).turned("R", "R1", (20, 20), "90").wire((20, 18), (20, 14)).label("A", (20, 14));
    assert_eq!(alone(turned).components[0].pins.get("2"), named("A", 4).as_ref());
    // Which of two pins with the same number is meant could not be said.
    let twin = sheet(PROJECT).part("Twin", "J1", (20, 20)).wire((22, 20), (25, 20)).label("A", (25, 20));
    assert!(alone(twin).components[0].pins.is_empty());
}

#[test]
fn marks_for_unused_pins_go_to_their_pins() {
    let one = || sheet(PROJECT).part("R", "R1", (20, 20));
    let lost = |what: &str| vec![(format!("marks for unused pins {what}"), 1)];
    let cases = [
        ("at the pin", one().unused((22, 20)), true, vec![]),
        ("at the end of its wire", one().wire((22, 20), (26, 20)).unused((26, 20)), true, vec![]),
        (
            "at both pins of a wire",
            one().wire((22, 20), (26, 20)).part("R", "R2", (28, 20)).unused((26, 20)).unused((22, 20)),
            true,
            vec![],
        ),
        (
            "between two pins",
            one().wire((22, 20), (24, 20)).wire((24, 20), (26, 20)).part("R", "R2", (28, 20)).unused((24, 20)),
            false,
            lost("that belong to no single pin"),
        ),
        ("nowhere", one().unused((40, 40)), false, lost("that belong to no single pin")),
    ];
    for (about, sheet, is_unused, left_out) in cases {
        let circuit = alone(sheet.clone());
        let first = circuit.components.iter().find(|component| component.reference == "R1").unwrap();
        assert_eq!(first.pins.get("2") == Some(&PinUse::Unused), is_unused, "{about}");
        assert_eq!(left_out_of(sheet), left_out, "{about}");
    }
    let twin = || sheet(PROJECT).part("Twin", "J1", (20, 20)).unused((22, 20));
    assert!(left_out_of(twin()).contains(&lost("whose number has a second pin")[0]));
    assert_eq!(alone(twin().unused((18, 20))).components[0].pins.get("1"), Some(&PinUse::Unused));
}
