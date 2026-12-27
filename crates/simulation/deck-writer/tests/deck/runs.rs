//! The texts of several runs.

use std::sync::Arc;

use allsmith_deck_writer::{part_values, write, write_changed};
use allsmith_electronics_model::{Component, ComponentSimulation, Passive, testing::Sample};
use allsmith_simulation_state::{Changes, PartValue};

use crate::{
    at_rest,
    models::{follower, regulated},
    parts, rc, state, supply, switched_on, with_values,
};

/// Those lines that are not the same in both, each with its number.
fn different<'a>(before: &'a str, after: &'a str) -> Vec<(usize, &'a str)> {
    assert_eq!(before.lines().count(), after.lines().count(), "{after}");
    let pairs = before.lines().zip(after.lines()).enumerate();
    pairs.filter(|(_, (before, after))| before != after).map(|(line, (_, after))| (line, after)).collect()
}

#[test]
fn t_deck_13_only_the_changed_numbers_differ_between_two_runs() {
    let sample = rc();
    let resistor = sample.circuit.components[0].id;
    let mut setup = switched_on();
    setup.sources.push(supply("OUT", 3.0));
    setup.sources[1].name = "other".into();
    let written = |changes: Changes| write_changed(&state(&sample), &setup, &changes).unwrap();
    let as_drawn = write(&state(&sample), &setup).unwrap();
    assert_eq!(written(Changes::default()), as_drawn);
    for (changes, expected) in [
        (Changes { components: [(resistor, 1010.0)].into(), ..Changes::default() }, (1, "r1 n2 n1 1.01e3")),
        (Changes { components: [(resistor, 0.0)].into(), ..Changes::default() }, (1, "r1 n2 n1 1e-3")),
        (Changes { sources: [(1, -2.5)].into(), ..Changes::default() }, (4, "v2 n1 0 dc -2.5e0")),
        (Changes { temperature: Some(-55.0), ..Changes::default() }, (5, ".temp -5.5e1")),
        (
            Changes { temperature: Some(27.0), components: [(resistor, 2e3)].into(), sources: [].into() },
            (1, "r1 n2 n1 2e3"),
        ),
    ] {
        let deck = written(changes);
        assert_eq!(different(&as_drawn.text, &deck.text), [expected]);
        assert_eq!(
            (deck.names, deck.basis, deck.asked),
            (as_drawn.names.clone(), as_drawn.basis.clone(), as_drawn.asked.clone())
        );
    }
}

fn with_fields(mut sample: Sample, fields: &[(&str, &str, &str)]) -> Sample {
    for (reference, name, text) in fields {
        let mut components = sample.circuit.components.iter_mut();
        let component = components.find(|component| component.reference == *reference).unwrap();
        Arc::make_mut(component).fields.insert((*name).into(), (*text).into());
    }
    sample
}

#[test]
fn only_parts_that_are_simulated_with_their_value_can_vary() {
    let sample =
        parts().with("R", &["R1", "R2", "R3", "R4"]).with("C", &["C1"]).with("L", &["L1"]).with("MCU", &["U1"]);
    let values = [("R1", "4k7"), ("R2", "DNP"), ("R3", "1k"), ("R4", "1k"), ("C1", "100n"), ("L1", "10uH")];
    let fields = [("R1", "TOLERANCE", "5%"), ("C1", "Tolerance", "±10 %"), ("L1", "Tolerance of it", "1%")];
    let mut sample = with_fields(with_values(sample, &values), &fields);
    fn component(sample: &mut Sample, place: usize) -> &mut Component {
        Arc::make_mut(&mut sample.circuit.components[place])
    }
    component(&mut sample, 2).fitted = false;
    component(&mut sample, 3).simulation = Some(ComponentSimulation::LeftOut);
    let found = part_values(&state(&sample));
    let found: Vec<_> = found
        .iter()
        .map(|PartValue { reference, kind, value, tolerance, .. }| (&**reference, *kind, *value, tolerance.as_deref()))
        .collect();
    let expected = [
        ("R1", Passive::Resistor, 4_700.0, Some("5%")),
        ("C1", Passive::Capacitor, 1e-7, Some("±10 %")),
        ("L1", Passive::Inductor, 1e-5, None),
    ];
    assert_eq!(found, expected);
}

#[test]
fn the_second_way_to_the_state_at_rest_has_the_same_changes() {
    let sample = regulated(&follower("REG")).with("R", &["R1"]);
    let sample = sample.connect("OUT", &[("R1", "1")]).connect("GND", &[("R1", "2")]);
    let sample = with_values(sample, &[("R1", "1k")]);
    let (components, sources) = ([(sample.id_of("R1"), 2e3)].into(), [(0, 4.0)].into());
    let changes = Changes { components, sources, temperature: Some(85.0) };
    let deck = write_changed(&state(&sample), &at_rest(), &changes).unwrap();
    let texts: Vec<String> = deck.switched_on.unwrap().texts().flatten().collect();
    for text in texts.iter().chain([&deck.text]) {
        assert!(text.contains(" 2e3\n") && text.contains(" dc 4e0\n") && text.contains("\n.temp 8.5e1\n"), "{text}");
    }
}
