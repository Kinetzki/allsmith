//! T-PLACE-02: what is connected lies together.

use std::sync::Arc;

use allsmith_copper_geometry::testing::mm;
use allsmith_electronics_model::{Component, ComponentId, PageId, Point, UnitPlace, testing::Sample};
use allsmith_placer::suggest;

use crate::{
    bench::{Bench, applied, open_length, placed_component, problems, suggested},
    pieces::{header, small, two_rows},
};

/// A chip with ten resistors, half of them in pairs.
fn group(bench: &mut Bench, name: &str) -> Vec<ComponentId> {
    let net = |index: usize| format!("{name}{index}");
    let nets: Vec<String> = (0..14).map(net).collect();
    let nets: Vec<&str> = nets.iter().map(String::as_str).collect();
    let mut ids = vec![bench.component(&format!("U{name}"), &two_rows(14, 1.27, 5.4), &nets)];
    for index in 0..10 {
        let other = if index < 5 { net(index + 20) } else { net(index + 15) };
        ids.push(bench.component(&format!("R{name}{index}"), &small(), &[&net(index), &other]));
    }
    ids
}

#[test]
fn t_place_02_two_groups_lie_apart_and_each_of_them_together() {
    let mut bench = Bench::new(60.0, 40.0);
    // Listed in turns, so that the order says nothing about who belongs together.
    let groups = [group(&mut bench, "A"), group(&mut bench, "B")];
    let state = bench.state();
    let suggestion = suggested(&state, None);
    let after = applied(&state, &suggestion);

    assert_eq!(suggestion.without_room, []);
    assert_eq!(problems(&after), Vec::<String>::new());
    assert!(open_length(&after) < open_length(&state) / 5.0, "{} of {}", open_length(&after), open_length(&state));

    let mean = |from: ComponentId, to: &[ComponentId]| {
        let place = |component| placed_component(&after, component).at;
        let others: Vec<f64> = to.iter().filter(|to| **to != from).map(|to| place(from).distance(place(*to))).collect();
        others.iter().sum::<f64>() / others.len() as f64
    };
    for (own, other) in [(0, 1), (1, 0)] {
        for component in &groups[own] {
            let [near, far] = [mean(*component, &groups[own]), mean(*component, &groups[other])];
            assert!(near < far, "{} lies nearer to the other group", placed_component(&after, *component).reference);
        }
    }
}

#[test]
fn t_place_02_a_new_component_goes_to_what_it_is_connected_to() {
    let mut bench = Bench::new(100.0, 80.0);
    let nets = ["A", "B", "C", "D", "E", "F", "G", "H"];
    let chip = bench.placed("U1", &two_rows(8, 1.27, 5.4), &nets, mm(80.0, 60.0), 0);
    bench.placed("U2", &two_rows(8, 1.27, 5.4), &["I", "J", "K", "L"], mm(20.0, 20.0), 0);
    let resistor = bench.component("R1", &small(), &["A", "B"]);
    let state = bench.state();
    let after = applied(&state, &suggested(&state, None));
    let away = placed_component(&after, resistor).at.distance(placed_component(&after, chip).at);
    assert!(away < 8e6, "{} mm", away / 1e6);
    assert_eq!(problems(&after), Vec::<String>::new());
}

/// Two chips on the same supplies and two capacitors, drawn crosswise.
#[test]
fn t_place_02_a_capacitor_goes_to_the_chip_that_it_is_drawn_next_to() {
    let mut bench = Bench::new(80.0, 40.0);
    let page = PageId::new();
    let mut sample = Sample::new();
    let mut draw = |id: ComponentId, reference: &str, at: Point| {
        let component = sample.component("R", reference);
        let units = component.units.iter().map(|unit| UnitPlace { page, at, ..*unit }).collect();
        sample.circuit.components.push(Arc::new(Component { id, units, ..component }));
    };
    let chip = two_rows(8, 1.27, 5.4);
    let supplied = |signal: &'static str| ["VCC", signal, "", "GND"];
    let chips = [("U1", 15.0, "S1"), ("U2", 65.0, "S2")].map(|(name, x, signal)| {
        let id = bench.placed(name, &chip, &supplied(signal), mm(x, 20.0), 0);
        draw(id, name, mm(x, 100.0));
        id
    });
    // Enough others for the supplies to be recognised.
    for index in 0..2 {
        let at = mm(30.0 + 20.0 * index as f64, 5.0);
        bench.placed(&format!("J{index}"), &header(2), &["VCC", "GND"], at, 0);
    }
    let capacitors = [("C1", 66.0), ("C2", 16.0)].map(|(name, x)| {
        let id = bench.component(name, &small(), &["VCC", "GND"]);
        draw(id, name, mm(x, 101.0));
        id
    });
    let state = bench.state();
    let after = applied(&state, &suggest(&state, Some(&sample.circuit), None));
    for (capacitor, chip) in capacitors.into_iter().zip([chips[1], chips[0]]) {
        let away = placed_component(&after, capacitor).at.distance(placed_component(&after, chip).at);
        assert!(away < 8e6, "{} mm", away / 1e6);
    }
    assert_eq!(problems(&after), Vec::<String>::new());
}
