//! T-BTOOL-12 and T-BTOOL-13: groups that are wired like the chosen components are found, whatever their names are.

use std::time::{Duration, Instant};

use allsmith_board_tools::{Channel, Channels, ToolError, channels};
use allsmith_copper_geometry::testing::mm;
use allsmith_electronics_model::{Angle, Side};

use crate::{
    bench::{Bench, item, names, sentences},
    motors::{CHANNELS, Change, INPUT, PROCESSOR, SHUNTS, SUPPLY, change, light, motors, resistor},
};

const ALL: &[&str] = &CHANNELS[0];

fn ask(bench: &Bench, components: &[&str]) -> Channels {
    channels(&bench.state(), &bench.scene.copper(), &names(components), &|| true).unwrap()
}

/// What stands for this component of the first channel.
fn partner(bench: &Bench, channel: &Channel, reference: &str) -> String {
    let state = bench.state();
    let own = item(&state, reference).to_string();
    let [_, other] = channel.pairs.iter().find(|[known, _]| *known == own).expect("each of the chosen ones has one");
    let called = state.footprints.iter().find(|placed| item(&state, &placed.reference).to_string() == *other);
    called.expect("it is on the board").reference.clone()
}

fn partners(bench: &Bench, channel: &Channel, references: &[&str]) -> Vec<String> {
    let mut partners: Vec<_> = references.iter().map(|own| partner(bench, channel, own)).collect();
    partners.sort();
    partners
}

fn sorted(names: &[&str]) -> Vec<String> {
    let mut names: Vec<_> = names.iter().map(|name| (*name).to_owned()).collect();
    names.sort();
    names
}

#[test]
fn t_btool_12_the_other_channels_are_found_component_by_component() {
    let bench = motors();
    let found = ask(&bench, ALL);
    assert_eq!(found.main, item(&bench.state(), "U5").to_string());
    assert_eq!((found.unlike, found.not_chosen), Default::default());
    // In the order of their drivers.
    let expected = [CHANNELS[3], CHANNELS[2], CHANNELS[1]];
    assert_eq!(found.groups.len(), expected.len());
    let mut supply = Vec::new();
    for (group, expected) in found.groups.iter().zip(expected) {
        assert_eq!((group.pairs.len(), &group.differences), (12, &Vec::new()));
        for role in (0..12).filter(|role| !SHUNTS.contains(role) && !SUPPLY.contains(role)) {
            assert_eq!(partner(&bench, group, ALL[role]), expected[role]);
        }
        // Both are wired in the same way.
        assert_eq!(partners(&bench, group, &ALL[SHUNTS]), sorted(&expected[SHUNTS]));
        supply.extend(partners(&bench, group, &ALL[SUPPLY]));
    }
    // All channels share the nets of these, so nothing tells whose they are. But tracks join the input capacitor with
    // the processor.
    supply.sort();
    assert_eq!(supply, sorted(&[&CHANNELS[1][SUPPLY], &CHANNELS[2][SUPPLY], &CHANNELS[3][SUPPLY]].concat()));
}

#[test]
fn t_btool_12_of_equal_ones_the_nearest_are_taken() {
    let mut bench = motors();
    for (channel, left) in CHANNELS.iter().zip([15.0, 25.0, 35.0, 45.0]).skip(1) {
        // Nearly where the finished channel has them.
        for (reference, [right, up]) in [(channel[0], [0.0, 0.0]), (channel[8], [12.0, 3.0]), (channel[9], [12.0, 1.4])]
        {
            let placed = change(&mut bench, reference);
            (placed.at, placed.angle, placed.side) = (mm(left + right, 40.0 + up), Angle::ZERO, Side::Front);
            placed.is_placed = true;
        }
    }
    let found = ask(&bench, ALL);
    for (group, expected) in found.groups.iter().zip([CHANNELS[3], CHANNELS[2], CHANNELS[1]]) {
        assert_eq!(partners(&bench, group, &ALL[SUPPLY]), sorted(&expected[SUPPLY]));
    }
}

#[test]
fn t_btool_12_tracks_tell_whose_a_component_is() {
    let mut bench = motors();
    // Laid out by hand, and beyond where the finished channel would have them.
    for (reference, at) in [("Q6", [45.0, 20.0]), ("C12", [45.0, 24.0])] {
        let placed = change(&mut bench, reference);
        (placed.at, placed.is_placed) = (mm(at[0], at[1]), true);
    }
    bench.scene.track_of("VBAT", "F.Cu", mm(45.0, 21.0), mm(44.2, 24.0));
    let supply: Vec<_> = ask(&bench, ALL).groups.iter().map(|group| partners(&bench, group, &ALL[SUPPLY])).collect();
    let has_it: Vec<_> = supply.iter().map(|partners| partners.contains(&"C12".to_owned())).collect();
    assert_eq!(has_it, [false, false, true], "{supply:?}");
}

#[test]
fn t_btool_12_what_was_not_chosen_and_other_values_are_named() {
    let mut bench = motors();
    change(&mut bench, "C7").value = "220n".into();
    let found = ask(&bench, &ALL[..11]);
    assert_eq!(sentences(&found.not_chosen), ["J3 has a like in every group, but was not chosen"]);
    let differences: Vec<_> = found.groups.iter().map(|group| sentences(&group.differences)).collect();
    assert_eq!(differences, [vec![], vec![], vec!["C7 is 220n, and C5 is 100n".to_owned()]]);
}

#[test]
fn t_btool_13_the_first_difference_is_named() {
    let one_more: Change = |bench| resistor(bench, "R99", ["GATEH2", "GND"]);
    let one_less: Change = |bench| bench.scene.footprints.retain(|placed| placed.reference != "J1");
    let on_another_net: Change = |bench| change(bench, "R16").nets[1] = Some("GATEH4".into());
    let of_another_kind: Change = |bench| {
        let transistor = change(bench, "Q1").footprint.clone();
        let placed = change(bench, "R9");
        (placed.footprint, placed.nets) =
            (transistor, [Some("GL3"), Some("GATEL3"), None].map(|net| net.map(Into::into)).into());
    };
    let cases = [
        (one_more, "U4 has R99 on GATEH2, and nothing like it is on GATEH1"),
        (one_less, "U4 has nothing like J3 on PHASE2"),
        (on_another_net, "U2 has R16 on GATEH4, and nothing like it is on GATEH1"),
        (of_another_kind, "U3 has R9 on GL3, which has another footprint than R12"),
    ];
    for (change, expected) in cases {
        let mut bench = motors();
        change(&mut bench);
        let found = ask(&bench, ALL);
        assert_eq!((found.groups.len(), sentences(&found.unlike)), (2, vec![expected.to_owned()]));
    }
}

#[test]
fn t_btool_13_each_group_that_differs_is_named_once() {
    let mut bench = Bench::new();
    let dividers = [
        ("R1", ["IN1", "OUT1"]),
        ("R2", ["OUT1", "GND"]),
        ("R3", ["IN2", "OUT2"]),
        ("R4", ["OUT2", "GND"]),
        ("R5", ["IN3", "OUT3"]),
        ("R6", ["OUT3", "GND"]),
        ("R7", ["OUT3", "GND"]),
    ];
    for (reference, nets) in dividers {
        resistor(&mut bench, reference, nets);
    }
    let found = ask(&bench, &["R1", "R2"]);
    let differs = "R5 has R7 on OUT3, and nothing like it is on OUT1".to_owned();
    assert_eq!((found.groups.len(), sentences(&found.unlike)), (1, vec![differs]));
    // Without the lower ones all three are alike, and each of those belongs to one of them.
    let found = ask(&bench, &["R1"]);
    assert_eq!((found.groups.len(), found.unlike), (2, vec![]));
    assert_eq!(sentences(&found.not_chosen), ["R2 has a like in every group, but was not chosen"]);
}

#[test]
fn t_btool_13_the_last_one_in_a_row_is_named() {
    let mut bench = Bench::new();
    resistor(&mut bench, "R1", ["DATA", "ROW1"]);
    for (reference, nets) in [("D1", ["ROW1", "ROW2"]), ("D2", ["ROW2", "ROW3"]), ("D3", ["ROW3", "ROW4"])] {
        light(&mut bench, reference, nets.map(Some));
    }
    light(&mut bench, "D4", [Some("ROW4"), None]);
    let found = ask(&bench, &["D1"]);
    let differs = "D4 has pad 4 on no net instead of a net like ROW2".to_owned();
    assert_eq!((found.groups.len(), sentences(&found.unlike)), (2, vec![differs]));
}

#[test]
fn t_btool_13_nothing_is_found_where_no_group_is_alike() {
    let mut bench = motors();
    for channel in 2..=4 {
        resistor(&mut bench, &format!("R9{channel}"), [&format!("GATEH{channel}"), "GND"]);
    }
    let of = |components: &[&str]| {
        let found = ask(&bench, components);
        (found.groups.len(), sentences(&found.unlike))
    };
    let one_more = |driver: &str, channel: u8| {
        format!("{driver} has R9{channel} on GATEH{channel}, and nothing like it is on GATEH1")
    };
    assert_eq!(of(ALL), (0, vec![one_more("U2", 4), one_more("U3", 3), one_more("U4", 2)]));
    let alone = "U1 has a footprint that only chosen components have".to_owned();
    assert_eq!(of(&[PROCESSOR, INPUT]), (0, vec![alone]));
}

#[test]
fn t_btool_13_only_components_of_the_circuit_are_compared() {
    let mut bench = motors();
    bench.loose("H1", [6.0, 6.0], [95.0, 95.0]);
    let refused = |components: &[&str], is_wanted| {
        let copper = bench.scene.copper();
        channels(&bench.state(), &copper, &names(components), &|| is_wanted).unwrap_err().to_string()
    };
    assert_eq!(refused(&[], true), "this needs at least 1 component, and there is none");
    assert_eq!(refused(&["U9"], true), "U9 is not on this board");
    assert_eq!(refused(&["U5", "H1"], true), "components names H1, which is not in the circuit");
    assert_eq!(refused(ALL, false), ToolError::NotWanted.to_string());
}

/// Two stars of equal parts. Each arm is a chain, so what is different at its end shows only there.
fn stars(arms: usize, length: usize) -> Bench {
    let mut bench = Bench::new();
    for (star, number) in [("A", 1), ("B", 1001)] {
        for (arm, place) in (0..arms).flat_map(|arm| (0..length).map(move |place| (arm, place))) {
            let net = |place| if place == 0 { star.to_owned() } else { format!("{star}{arm}_{place}") };
            let reference = format!("R{}", number + arm * length + place);
            resistor(&mut bench, &reference, [&net(place), &net(place + 1)]);
        }
    }
    bench
}

#[test]
#[ignore = "slow"]
fn t_btool_13_64_components_are_compared_within_10_s() {
    let chosen: Vec<_> = (1..=64).map(|number| format!("R{number}")).collect();
    let mut bench = stars(8, 8);
    let ask = |bench: &Bench| {
        let begin = Instant::now();
        let found = channels(&bench.state(), &bench.scene.copper(), &chosen, &|| true).unwrap();
        assert!(begin.elapsed() < Duration::from_secs(10), "it took {:?}", begin.elapsed());
        found
    };
    assert_eq!(ask(&bench).groups.len(), 1);
    // No arm of the chosen star fits this one, but there are 40,320 ways to try them.
    resistor(&mut bench, "R2000", ["B7_8", "GND"]);
    let found = ask(&bench);
    let given_up = "was not compared to the end, because too much is wired in the same way";
    assert_eq!((found.groups.len(), found.unlike[0].reason.as_str()), (0, given_up));
}
