//! T-PLACE-01: 300 components of very different sizes.

use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};

use allsmith_copper_geometry::testing::mm;
use allsmith_electronics_model::{Angle, ComponentId, Side, TextPlace};
use allsmith_electronics_state::BoardState;

use crate::{
    bench::{Bench, applied, open_length, placed_component, problems, suggested},
    pieces::{four_rows, header, mounting_hole, small, socket, two_pads, two_rows, wired},
};

const GROUPS: usize = 10;

/// Controllers with everything around them, four holes for the corners and six sockets, on a board with room for them.
pub fn large(groups: usize) -> (Bench, Vec<ComponentId>) {
    let scale = (groups as f64 / 10.0).sqrt();
    let mut bench = Bench::new(150.0 * scale, 115.0 * scale);
    let mut ids = Vec::new();
    let (controller, amplifier, pins) = (four_rows(64, 0.5), two_rows(8, 1.27, 5.4), header(10));
    let (chip_resistor, resistor) = (small(), wired());
    let (capacitor, electrolytic) = (two_pads(3.0, [1.2, 2.7], [4.6, 3.2]), two_pads(6.6, [3.0, 1.6], [10.2, 8.8]));
    let (plug, hole) = (socket(5), mounting_hole());
    for group in 0..groups {
        let name = |net: &str, index: usize| format!("{net}{group}.{index}");
        let next = |net: &str, index: usize| format!("{net}{}.{index}", (group + 1) % groups);
        let mut add = |reference: String, footprint, nets: Vec<String>| {
            let nets: Vec<&str> = nets.iter().map(String::as_str).collect();
            ids.push(bench.component(&reference, footprint, &nets));
        };
        let controller_nets = (0..64).map(|pin| match pin % 16 {
            0 => "VCC".to_owned(),
            15 => "GND".to_owned(),
            1..=4 => name("DATA", pin),
            5 | 6 => name("LINK", pin % 16 + pin / 16 * 2),
            7 | 8 => next("LINK", pin % 16 - 2 + pin / 16 * 2),
            9 => name("SIGNAL", pin / 16),
            _ => String::new(),
        });
        add(format!("U{group}"), &controller, controller_nets.collect());
        for index in 0..2 {
            let nets = [name("IN", index), name("OUT", index), "GND".into(), name("SIGNAL", index)];
            let nets = nets.into_iter().chain(["".into(), name("PIN", index), "".into(), "VCC".into()]).collect();
            add(format!("U{group}{index}1"), &amplifier, nets);
        }
        for index in 0..12 {
            let other = if index % 3 == 0 { name("PIN", index) } else { name("IN", index % 2) };
            add(
                format!("R{group}{index:02}"),
                &chip_resistor,
                vec![name("DATA", index / 4 * 16 + index % 4 + 1), other],
            );
        }
        for index in 0..4 {
            add(format!("C{group}0{index}"), &chip_resistor, vec!["VCC".into(), "GND".into()]);
        }
        for index in 0..5 {
            add(format!("C{group}1{index}"), &capacitor, vec![name("OUT", index % 2), name("PIN", 6 + index % 3)]);
        }
        for index in 0..3 {
            add(format!("R{group}2{index}"), &resistor, vec![name("SIGNAL", 2 + index % 2), name("PIN", index)]);
        }
        add(format!("C{group}30"), &electrolytic, vec!["VCC".into(), "GND".into()]);
        add(format!("J{group}"), &pins, (0..10).map(|pin| name("PIN", pin)).collect());
    }
    for index in 0..4 {
        ids.push(bench.component(&format!("H{index}"), &hole, &[]));
    }
    for index in 0..6 {
        let nets = ["VCC", &format!("LINK{index}.5"), &format!("LINK{index}.6"), "", "GND"].map(str::to_owned);
        ids.push(bench.component(&format!("J{}", groups + index), &plug, &nets.each_ref().map(String::as_str)));
    }
    (bench, ids)
}

/// Some are locked, some stand on the back, and some have no place yet.
struct Probe {
    name: &'static str,
    state: BoardState,
    chosen: Option<Vec<ComponentId>>,
    expected: BTreeSet<ComponentId>,
}

fn probes() -> Vec<Probe> {
    let (mut settled, ids) = large(GROUPS);
    assert_eq!(ids.len(), 300);
    let fresh = settled.state();
    settled.scene.footprints = applied(&fresh, &suggested(&fresh, None)).footprints;
    let ten: Vec<ComponentId> = ids.iter().copied().step_by(30).collect();
    let locked = [ten[3], ten[7]];
    for component in locked {
        settled.change(component, |placed| placed.is_locked = true);
    }

    let (mut both, on_both) = large(GROUPS);
    let on_the_back: Vec<ComponentId> = on_both.iter().copied().skip(2).step_by(3).collect();
    for (index, component) in on_the_back.iter().enumerate() {
        both.change(*component, |placed| {
            placed.is_placed = true;
            placed.side = Side::Back;
            placed.at = mm(200.0 + (index / 10) as f64 * 30.0, (index % 10) as f64 * 30.0);
        });
    }
    vec![
        Probe { name: "all", state: fresh, chosen: None, expected: ids.iter().copied().collect() },
        Probe {
            name: "10 chosen",
            state: settled.state(),
            expected: ten.iter().copied().filter(|component| !locked.contains(component)).collect(),
            chosen: Some(ten),
        },
        Probe {
            name: "components on both sides",
            state: both.state(),
            chosen: Some(on_both.clone()),
            expected: on_both.into_iter().collect(),
        },
    ]
}

#[test]
#[ignore = "slow"]
fn t_place_01_300_components_lie_inside_and_none_overlap() {
    for Probe { name, state, chosen, expected } in probes() {
        let start = Instant::now();
        let suggestion = suggested(&state, chosen.as_deref());
        let taken = start.elapsed();
        println!("{name}: {taken:?}, {:.0} mm open", open_length(&applied(&state, &suggestion)));

        assert!(taken < Duration::from_secs(10), "{name} takes {taken:?}");
        assert_eq!(suggestion.without_room, [], "{name}");
        let placed: BTreeSet<_> = suggestion.placements.iter().map(|placement| placement.component).collect();
        assert_eq!(placed, expected, "{name}");
        assert_eq!(placed.len(), suggestion.placements.len(), "{name}");
        assert_eq!(problems(&applied(&state, &suggestion)), Vec::<String>::new(), "{name}");
        for placement in &suggestion.placements {
            let before = placed_component(&state, placement.component);
            assert_eq!(placement.side, before.side, "{name}: {}", before.reference);
            assert!(placement.angle.quarters().is_some(), "{name}: {}", before.reference);
            assert!([placement.at.x, placement.at.y].iter().all(|value| value % 100_000 == 0), "{name}: {placement:?}");
        }
    }
}

#[test]
#[ignore = "slow"]
fn t_place_01_the_same_board_gives_the_same_suggestion_in_any_order() {
    let (bench, ids) = large(GROUPS);
    let state = bench.state();
    let chosen: Vec<ComponentId> = ids.iter().copied().step_by(2).collect();
    let first = suggested(&state, Some(&chosen));
    let mut turned = state.clone();
    turned.footprints.reverse();
    assert_eq!(suggested(&turned, Some(&chosen)), first);
    assert_eq!(suggested(&state, Some(&chosen)), first);
}

#[test]
fn t_place_01_locks_and_texts_stay_as_they_were() {
    let mut bench = Bench::new(40.0, 30.0);
    let [moved, locked] =
        [("R1", 10.0), ("R2", 20.0)].map(|(name, x)| bench.placed(name, &small(), &["A", "B"], mm(x, 10.0), 45));
    let text = TextPlace { at: mm(1.0, 2.0), ..small().reference_text.place };
    bench.change(moved, |placed| (placed.reference_place, placed.side) = (Some(text), Side::Back));
    bench.change(locked, |placed| placed.is_locked = true);
    bench.component("R3", &small(), &["A", "B"]);

    let suggestion = suggested(&bench.state(), Some(&[moved, locked]));
    let [placement] = &suggestion.placements[..] else { panic!("only one can be moved: {suggestion:?}") };
    assert_eq!((placement.component, placement.locked), (moved, false));
    assert_eq!((placement.reference_text, placement.value_text), (Some(text), None));
    assert_eq!((placement.side, placement.angle == Angle::from_degrees(45)), (Side::Back, false));
    assert_eq!(suggestion.without_room, []);
}
