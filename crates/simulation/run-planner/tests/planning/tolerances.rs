use std::collections::BTreeSet;

use allsmith_doc_checks::DocError;
use allsmith_run_planner::{Measurements, plan};
use allsmith_simulation_state::{Changes, PartValue};
use serde_json::{Value, json};

use crate::{carried_out, parts, runs, setup};

fn extremes(of: Value) -> Value {
    json!({ "type": "tolerances", "way": { "type": "extremes" }, "of": of })
}

fn random(runs: u16, starting_number: u32) -> Value {
    let way = json!({ "type": "random", "runs": runs, "starting_number": starting_number });
    json!({ "type": "tolerances", "way": way, "of": { "resistors": 1, "sources": 2 } })
}

/// Of 5 V over both resistors, what is there between them.
fn middle(parts: &[PartValue], changes: &Changes) -> f64 {
    let [r1, r2] = [0, 1].map(|part| *changes.components.get(&parts[part].component).unwrap_or(&parts[part].value));
    5.0 * r2 / (r1 + r2)
}

/// What is different, in percent.
fn percent(parts: &[PartValue], changes: &Changes) -> Vec<i64> {
    let of = |part: &PartValue| changes.components.get(&part.component).map_or(0.0, |value| value / part.value - 1.0);
    parts.iter().map(|part| (of(part) * 100.0).round() as i64).collect()
}

#[test]
fn t_plan_04_extremes_finds_out_which_way_each_part_pushes_a_measurement() {
    let parts = parts();
    let plan_for =
        |measurements: &[&str]| plan(&setup(extremes(json!({ "resistors": 1 })), measurements), &parts).unwrap();
    let plan = plan_for(&["middle"]);
    let (runs, measured) = carried_out(&plan, |changes| vec![Some(middle(&parts, changes))]);
    let ends: Vec<_> = runs.iter().map(|changes| percent(&parts, changes)).collect();
    assert_eq!(ends, [[0, 0, 0], [1, 0, 0], [0, 1, 0], [1, -1, 0], [-1, 1, 0]]);
    let [lowest, highest] = [&measured[3], &measured[4]].map(|run| run[0].unwrap());
    assert!((lowest - 2.475).abs() < 1e-9 && (highest - 2.525).abs() < 1e-9, "{lowest} {highest}");

    let influences = &plan.varied(&measured).tolerances.unwrap().influences;
    let [first, second] = &influences[0][..] else { panic!("{influences:?}") };
    assert_eq!((&*first.part, &*second.part), ("R1", "R2"));
    assert!(first.change < 0.0 && second.change > 0.0, "{influences:?}");

    let both = |changes: &Changes| vec![Some(middle(&parts, changes)), Some(-middle(&parts, changes))];
    let runs = carried_out(&plan_for(&["middle", "inverted"]), both).0;
    let ends: Vec<_> = runs[3..].iter().map(|changes| percent(&parts, changes)).collect();
    assert_eq!(ends, [[1, -1, 0], [-1, 1, 0], [-1, 1, 0], [1, -1, 0]]);
}

#[test]
fn t_plan_05_the_same_starting_number_gives_the_same_values() {
    let parts = parts();
    let of = |count: u16, start: u32| runs(&setup(random(count, start), &["middle"]), &parts);
    let first = of(100, 7);
    assert_eq!((first.len(), &first[0]), (101, &Changes::default()), "one is as drawn, to compare them with");
    assert_eq!(of(100, 7), first);
    assert_ne!(of(100, 8), first);
    assert_eq!(of(1, 7), first[..2]);
    let many = of(1_000, 7);
    assert_eq!((many.len(), &many[..101]), (1_001, &first[..]));
    let mut all = BTreeSet::new();
    for changes in &many[1..] {
        assert_eq!(changes.components.len(), 2, "the capacitor has no tolerance");
        let supply = changes.sources[&1];
        assert!((4.9..=5.1).contains(&supply), "{supply}");
        all.insert(supply.to_bits());
        for value in changes.components.values() {
            assert!((9_900.0..=10_100.0).contains(value), "{value}");
            all.insert(value.to_bits());
        }
    }
    assert_eq!(all.len(), 3_000, "none comes twice");
}

#[test]
fn t_plan_06_the_field_of_a_component_counts_before_its_kind() {
    let with = |tolerances: [Option<&str>; 3]| {
        let mut parts = parts();
        for (part, tolerance) in parts.iter_mut().zip(tolerances) {
            part.tolerance = tolerance.map(str::to_owned);
        }
        parts
    };
    for (tolerances, expected, with_and_without, unread) in [
        ([None, None, None], [1, 1, 0], (2, 1), vec![]),
        ([Some("5%"), Some(" "), Some("10 %")], [5, 1, 10], (3, 0), vec![]),
        ([Some("0"), None, None], [0, 1, 0], (2, 1), vec![]),
        ([Some("5"), None, Some("J")], [0, 1, 0], (1, 0), vec![("R1", "5"), ("C1", "J")]),
    ] {
        let parts = with(tolerances);
        let setup = setup(extremes(json!({ "resistors": 1 })), &["sum"]);
        let plan = plan(&setup, &parts).unwrap();
        // Everything pushes it up.
        let sum =
            |changes: &Changes| vec![Some(changes.components.values().map(|value| value.abs().log10() + 20.0).sum())];
        let (runs, measured) = carried_out(&plan, sum);
        assert_eq!(percent(&parts, runs.last().unwrap()), expected, "{tolerances:?}");
        let shown = plan.varied(&measured).tolerances.unwrap();
        assert_eq!((shown.with, shown.without), with_and_without, "{tolerances:?}");
        let unreadable: Vec<_> = shown.unreadable.iter().map(|part| (&*part.reference, &*part.text)).collect();
        assert_eq!(unreadable, unread);
    }
}

fn refused(variation: Value, measurements: &[&str], parts: &[PartValue]) -> (String, String) {
    match plan(&setup(variation, measurements), parts) {
        Err(DocError::InvalidArgs { field, reason }) => (field, reason),
        other => panic!("{other:?}"),
    }
}

#[test]
fn t_plan_07_a_variation_that_is_too_large_is_refused_before_anything_runs() {
    let list = |count: usize| json!({ "list": vec![1; count] });
    let sweep = |count| json!({ "type": "sweep", "of": { "component": "R1" }, "values": list(count) });
    let temperatures = |count| json!({ "type": "temperatures", "values": list(count) });
    let many: Vec<PartValue> = (0..497).map(|_| parts()[0].clone()).collect();
    let of_resistors = extremes(json!({ "resistors": 1 }));
    for (variation, field, limit) in [
        (sweep(51), "variation.values.list", "50"),
        (temperatures(21), "variation.values.list", "20"),
        (random(1_001, 0), "variation.way.runs", "1000"),
    ] {
        let (at, reason) = refused(variation, &["middle"], &parts());
        assert!(at == field && reason.contains(limit), "{at}: {reason}");
    }
    let (field, reason) = refused(of_resistors.clone(), &["middle", "peak"], &many);
    assert!(field == "variation.way" && reason.contains("502") && reason.contains("500"), "{field}: {reason}");
    assert!(plan(&setup(of_resistors, &["middle"]), &many).is_ok(), "these are 500");
}

#[test]
fn t_plan_08_extremes_needs_something_to_decide_by() {
    let parts = parts();
    let of_resistors = || extremes(json!({ "resistors": 1 }));
    assert_eq!(refused(of_resistors(), &[], &parts).0, "measurements");
    assert_eq!(refused(extremes(json!({})), &["middle"], &parts).0, "variation.of", "nothing has a tolerance");
    assert_eq!(refused(extremes(json!({ "resistors": 0 })), &["middle"], &parts).0, "variation.of");

    let plan_for = |measurements: &[&str]| plan(&setup(of_resistors(), measurements), &parts).unwrap();
    let only_r1 = |changes: &Changes| vec![Some(changes.components.get(&parts[0].component).copied().unwrap_or(1e4))];
    let runs = carried_out(&plan_for(&["first"]), only_r1).0;
    let ends: Vec<_> = runs[3..].iter().map(|changes| percent(&parts, changes)).collect();
    assert_eq!(ends, [[-1, 0, 0], [1, 0, 0]], "R2 does nothing to it, so it stays as drawn");

    let nothing = |_: &Changes| -> Measurements { vec![None, None] };
    assert_eq!(carried_out(&plan_for(&["one", "two"]), nothing).0.len(), 1);
    let second_only = |changes: &Changes| vec![None, only_r1(changes)[0]];
    let runs = carried_out(&plan_for(&["one", "two"]), second_only).0;
    assert_eq!((runs.len(), percent(&parts, &runs[3])), (5, vec![-1, 0, 0]));
    // At its upper end R1 leads to no value, so nobody knows where it pushes.
    let lost_with_r1 = |changes: &Changes| vec![(percent(&parts, changes)[0] == 0).then(|| middle(&parts, changes))];
    let runs = carried_out(&plan_for(&["middle"]), lost_with_r1).0;
    assert_eq!(percent(&parts, &runs[4]), [0, 1, 0]);
}

#[test]
fn plans_differ_in_their_values_and_in_the_names_that_results_have() {
    let parts = parts();
    let planned = |variation: Value, parts: &[PartValue]| plan(&setup(variation, &["middle"]), parts).unwrap();
    let of_resistors = |percent: u8| extremes(json!({ "resistors": percent }));
    let before = planned(of_resistors(1), &parts);
    let renamed = |place: usize| {
        let mut parts = parts.clone();
        parts[place].reference = "X17".into();
        parts
    };
    assert_eq!(planned(of_resistors(1), &renamed(2)), before, "the capacitor has no tolerance");
    let mut changed = parts.clone();
    changed[0].value = 12_000.0;
    let mut stated = parts.clone();
    stated[1].tolerance = Some("5%".into());
    for (percent, parts) in [(2, &parts), (1, &changed), (1, &stated), (1, &renamed(0))] {
        assert_ne!(planned(of_resistors(percent), parts), before);
    }
    assert_ne!(planned(random(100, 7), &parts), planned(random(100, 8), &parts));
}
