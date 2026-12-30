//! Moves of all kinds in circuits of all kinds. No pin ever gets another net.

use std::collections::{BTreeMap, BTreeSet};

use allsmith_circuit_drafter::{CircuitStep, NewComponent, NewLabel, NewSupply};
use allsmith_electronics_model::*;
use allsmith_electronics_state::{Net, NetPin};

use crate::common::*;

/// Of the grid, in micrometres.
const STEP: i64 = 1_270;
const TURNS: [Turn; 4] = [Turn::None, Turn::Quarter, Turn::Half, Turn::ThreeQuarters];

/// Twelve components that stand close together, with a few or many wires, names and supply symbols between them.
pub fn tangle(numbers: &mut Numbers) -> Bench {
    let mut bench = Bench::empty();
    let parts = (0..12).map(|_| NewComponent {
        at: Some(point((STEP * (20 + numbers.below(80) as i64), STEP * (20 + numbers.below(60) as i64)))),
        turn: numbers.one_of(&TURNS),
        mirrored: numbers.once_in(2),
        ..part(numbers.one_of(&["Device:R", "Device:C", "Device:MCU"]))
    });
    bench.change(&[add(parts.collect::<Vec<_>>())]);
    let page = bench.first_page().id;
    let pins = pins(&bench);
    let mut ends = Vec::new();
    for _ in 0..3 + numbers.below(14) {
        let [from, to] = [0; 2].map(|_| bench.end(&pins[numbers.below(pins.len())]));
        let corner = if numbers.once_in(2) { (from.0, to.1) } else { (to.0, from.1) };
        let run = vec![point(from), point(corner), point(to)];
        bench.try_change(CircuitStep::AddWires { page, wires: vec![run] });
        ends.extend([from, corner, to]);
    }
    for net in ["A", "B", "GND"] {
        let [name, other] = [0; 2].map(|_| ends[numbers.below(ends.len())]);
        let label = NewLabel { net: net.into(), at: point(name), turn: numbers.one_of(&TURNS) };
        bench.try_change(CircuitStep::AddLabels { page, labels: vec![label] });
        let symbol = LibraryRef::new("Device", "GND");
        let (turn, mirrored) = (numbers.one_of(&TURNS), false);
        let supply = NewSupply { symbol, net: None, at: point(other), turn, mirrored };
        bench.try_change(CircuitStep::AddSupplies { page, supplies: vec![supply] });
        for _ in 0..3 {
            bench.try_change(connect(net, &[&pins[numbers.below(pins.len())]]));
        }
    }
    bench
}

pub fn pins(bench: &Bench) -> Vec<String> {
    let components = bench.circuit().components.iter();
    let pins = components.flat_map(|component| {
        let count = if component.reference.starts_with('U') { 5 } else { 2 };
        (1..=count).map(|number| format!("{}.{number}", component.reference))
    });
    pins.collect()
}

/// Everything that can be moved.
fn items(bench: &Bench) -> Vec<String> {
    let page = bench.first_page();
    let components = bench.circuit().components.iter().map(|component| component.reference.clone());
    let wires = page.wires.iter().map(|wire| format!("wire:{}", wire.id));
    let labels = page.labels.iter().map(|label| format!("label:{}", label.id));
    let supplies = page.supplies.iter().map(|supply| format!("supply:{}", supply.id));
    components.chain(wires).chain(labels).chain(supplies).collect()
}

/// In a third of all cases, it also turns or mirrors.
fn any_move(numbers: &mut Numbers, items: &[&str]) -> CircuitStep {
    let mut steps = |most: usize| STEP * (numbers.below(2 * most + 1) as i64 - most as i64);
    let (by, around) = ((steps(8), steps(8)), (steps(30) + 60 * STEP, steps(30) + 50 * STEP));
    if numbers.below(3) > 0 {
        return move_by(items, by);
    }
    turn_and_move(items, numbers.one_of(&TURNS), numbers.once_in(2), around, by)
}

/// Where every pin of the moved components ends.
fn ends(bench: &Bench, items: &[&str]) -> BTreeMap<String, At> {
    let is_moved = |pin: &String| items.contains(&pin.split('.').next().unwrap_or_default());
    pins(bench).into_iter().filter(is_moved).map(|pin| (pin.clone(), bench.end(&pin))).collect()
}

fn lines(bench: &Bench) -> BTreeMap<WireId, [Point; 2]> {
    bench.first_page().wires.iter().map(|wire| (wire.id, [wire.from, wire.to])).collect()
}

/// The wires that belong to no net with something that moves.
fn others(bench: &Bench, items: &[&str]) -> BTreeSet<WireId> {
    let (netlist, page) = (bench.nets(), bench.first_page());
    let is_moved = |kind: &str, id: String| items.contains(&format!("{kind}:{id}").as_str());
    let names = page.labels.iter().filter(|label| is_moved("label", label.id.to_string()));
    let supplies = page.supplies.iter().filter(|supply| is_moved("supply", supply.id.to_string()));
    let names = names.map(|label| (&label.net, label.at)).chain(supplies.map(|supply| (&supply.net, supply.at)));
    let (names, places): (Vec<&NetName>, Vec<Point>) = names.unzip();
    let components: BTreeSet<ComponentId> =
        items.iter().filter(|item| !item.contains(':')).map(|item| bench.component(item).id).collect();
    let named: BTreeSet<String> =
        pins(bench).into_iter().filter(|pin| places.contains(&point(bench.end(pin)))).collect();
    let lines = lines(bench);
    let is_other = |net: &&Net| {
        let is_moving = |pin: &NetPin| {
            let component = bench.circuit().component(pin.component).expect("the component is in the circuit");
            components.contains(&pin.component) || named.contains(&format!("{}.{}", component.reference, pin.number))
        };
        let is_dragged = |wire: &WireId| {
            is_moved("wire", wire.to_string()) || places.iter().any(|place| lies_on(*place, lines[wire]))
        };
        // Where two names meet, the net has only one of them.
        !names.contains(&&net.name) && !net.pins.iter().any(is_moving) && !net.wires.iter().any(is_dragged)
    };
    netlist.nets().iter().filter(is_other).flat_map(|net| net.wires.iter().copied()).collect()
}

fn lies_on(point: Point, [from, to]: [Point; 2]) -> bool {
    let is_between = |at: i64, one: i64, other: i64| (one.min(other)..=one.max(other)).contains(&at);
    is_between(point.x, from.x, to.x) && is_between(point.y, from.y, to.y)
}

#[test]
#[ignore = "slow"]
fn t_elec_04_every_pin_keeps_its_net_wherever_things_go() {
    let (mut moves, mut refused) = (0, 0);
    for round in 0..60 {
        let mut numbers = Numbers(round);
        let mut bench = tangle(&mut numbers);
        for _ in 0..12 {
            let known = items(&bench);
            let count = 1 + numbers.below(3);
            let picked: Vec<&str> = (0..count).map(|_| known[numbers.below(known.len())].as_str()).collect();
            let step = any_move(&mut numbers, &picked);
            let before = bench.clone();
            moves += 1;
            if !bench.try_change(step.clone()) {
                refused += 1;
                continue;
            }
            let case = format!("round {round}, {step:?}");
            assert_eq!(bench.connected(), before.connected(), "{case}");
            let CircuitStep::Move { by, turn, mirrored, around, .. } = step else { panic!("it is a move") };
            let around = around.unwrap_or_default();
            let frame = Frame::on_page(around + by, turn, mirrored);
            let goals = ends(&before, &picked).into_iter().map(|(pin, end)| (pin, frame.point(point(end) - around)));
            let ends = ends(&bench, &picked).into_iter().map(|(pin, end)| (pin, point(end)));
            assert!(ends.eq(goals), "{case}: a symbol stands somewhere else");
            let (old, new) = (lines(&before), lines(&bench));
            assert!(
                others(&before, &picked).iter().all(|wire| old[wire] == new[wire]),
                "{case}: another net has moved"
            );
            for (wire, [from, to]) in &new {
                assert!(from != to && (from.x == to.x || from.y == to.y), "{case}: wire {wire} is slanted or a point");
            }
        }
    }
    assert!(refused * 4 < moves, "{refused} of {moves} moves are refused");
}

#[test]
#[ignore = "slow"]
fn t_elec_04_ten_moves_leave_no_heap_of_wires() {
    let mut worst = 0;
    for round in 100..160 {
        let mut numbers = Numbers(round);
        let mut bench = tangle(&mut numbers);
        let component = format!("R{}", 1 + numbers.below(2));
        if bench.circuit().by_reference(&component).is_none() {
            continue;
        }
        let before = bench.wires().len();
        // Each pin can be held at its end, and also where the wire of its name ends.
        let held = 2 + bench.component(&component).pins.len();
        let mut done = 0;
        for _ in 0..40 {
            done += usize::from(bench.try_change(any_move(&mut numbers, &[&component])));
            if done == 10 {
                break;
            }
        }
        let after = bench.wires().len();
        assert!(after <= before + 4 * held, "round {round}: {before} wires have become {after}");
        worst = worst.max(after.saturating_sub(before));
    }
    assert!(worst > 0, "the moves have done nothing to the wires");
}
