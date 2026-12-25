//! Whole circuits, and names that come and go in long sequences.

mod common;

use std::collections::{BTreeMap, BTreeSet};

use allsmith_circuit_drafter::{CircuitStep, PinName};

use common::*;

/// 300 components with 1,000 pins on 250 nets. Each net joins the same pin of four components that lie far apart.
#[test]
fn t_draft_03_a_circuit_of_300_components_is_drafted_at_once() {
    let parts = (0..300).map(|index| part(if index % 3 == 2 { "Device:R" } else { "Device:MCU" }));
    let mut nets: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (component, pin) in (0..200).flat_map(|component| (1..=5).map(move |pin| (component, pin))) {
        let net = nets.entry(format!("NET_{pin}_{}", component % 50)).or_default();
        net.insert(format!("U{}.{pin}", component + 1));
    }
    let connected = nets.iter().map(|(net, pins)| CircuitStep::Connect {
        net: net.as_str().into(),
        pins: pins.iter().cloned().map(PinName).collect(),
    });
    let steps: Vec<_> = [add(parts)].into_iter().chain(connected).collect();

    let mut bench = Bench::empty();
    let commands = bench.change(&steps);
    assert_eq!(commands.len(), 3, "two symbols and one edit");
    assert_eq!(bench.connected(), nets);
    assert!(bench.nets().meetings.is_empty());
    assert!(bench.circuit().components.iter().all(|component| component.units.len() == 1));
}

#[test]
fn t_draft_03_names_that_come_and_go_leave_what_a_list_of_them_would() {
    let mut numbers = Numbers(11);
    for round in 0..40 {
        let mut bench = Bench::empty();
        bench.change(&[resistors(6)]);
        let mut written: BTreeMap<String, String> = BTreeMap::new();
        let mut steps = Vec::new();
        for _ in 0..60 {
            let pin = format!("R{}.{}", numbers.below(6) + 1, numbers.below(2) + 1);
            if numbers.below(4) == 0 {
                steps.push(disconnect(&[&pin]));
                written.remove(&pin);
            } else {
                let net = ["SDA", "SCL", "GND"][numbers.below(3)];
                steps.push(connect(net, &[&pin]));
                written.insert(pin, net.to_owned());
            }
        }
        for steps in steps.chunks(numbers.below(30) + 1) {
            bench.change(steps);
        }
        let mut nets: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (pin, net) in written {
            nets.entry(net).or_default().insert(pin);
        }
        assert_eq!(bench.connected(), nets, "round {round}");
        assert!(bench.nets().meetings.is_empty(), "round {round}");
    }
}
