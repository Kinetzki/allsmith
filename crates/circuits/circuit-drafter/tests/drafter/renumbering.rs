//! T-DRAFT-11: components are numbered by where they stand.

use std::{collections::BTreeSet, sync::Arc};

use allsmith_circuit_drafter::{DraftError, NumberOrder, renumbered};
use allsmith_doc_model::DocError;
use allsmith_electronics_model::{testing::Sample, *};
use serde_json::json;

use crate::common::*;

/// The symbol and the reference of a component, and for each of its units the index of its page and its place there.
type Placed<'a> = (&'a str, &'a str, &'a [(usize, At)]);

/// On two pages.
fn placed(components: &[Placed]) -> Bench {
    let mut sample = Sample::new();
    sample.symbols.push(Arc::new(gates()));
    let second = Page::new(PageId::new(), "Page 2");
    sample.circuit.pages.push(Arc::new(second));
    let pages: Vec<PageId> = sample.circuit.pages.iter().map(|page| page.id).collect();
    for (symbol, reference, places) in components {
        let mut component = sample.component(symbol, reference);
        let units = places.iter().zip(1..).map(|((page, at), unit)| UnitPlace {
            unit,
            page: pages[*page],
            at: point(*at),
            ..component.units[0]
        });
        component.units = units.collect();
        sample.circuit.components.push(Arc::new(component));
    }
    Bench::new(sample)
}

/// `R2` stands one step of the grid higher than the others in the first row. `U3` has a unit on each page.
fn two_pages() -> Bench {
    placed(&[
        ("R", "R1", &[(1, (50_800, 101_600))]),
        ("R", "R9", &[(0, (50_800, 101_600))]),
        ("R", "R2", &[(0, (101_600, 153_670))]),
        ("C", "C7", &[(0, (152_400, 152_400))]),
        ("R", "R5", &[(0, (50_800, 152_400))]),
        ("Gates", "U3", &[(1, (101_600, 101_600)), (0, (203_200, 50_800))]),
        ("Gates", "U1", &[(0, (228_600, 50_800))]),
    ])
}

/// What each component is called now, by what it was called.
fn names(before: &Bench, after: &Bench) -> Vec<String> {
    let components = before.circuit().components.iter().zip(&after.circuit().components);
    let names = components.map(|(old, new)| {
        assert_eq!(old.id, new.id);
        format!("{} {}", old.reference, new.reference)
    });
    let mut names: Vec<String> = names.collect();
    names.sort_unstable();
    names
}

#[test]
fn t_draft_11_components_are_numbered_as_they_are_read() {
    let before = two_pages();
    let cases = [
        (NumberOrder::Rows, ["C7 C1", "R1 R4", "R2 R2", "R5 R1", "R9 R3", "U1 U2", "U3 U1"]),
        (NumberOrder::Columns, ["C7 C1", "R1 R4", "R2 R3", "R5 R1", "R9 R2", "U1 U2", "U3 U1"]),
    ];
    for (order, expected) in cases {
        let mut bench = before.clone();
        bench.change(&[renumber(order, None)]);
        assert_eq!(names(&before, &bench), expected, "{order:?}");
        assert_eq!(bench.circuit().pages, before.circuit().pages, "{order:?}: nothing else changes");
        assert_eq!(bench.draft(&[renumber(order, None)]), Ok(vec![]), "{order:?}: a second time changes nothing");
    }
}

#[test]
fn t_draft_11_the_new_names_are_told_beforehand() {
    let bench = two_pages();
    let told = |order, only: Option<&[&str]>| {
        let only = only.map(|names| names.iter().map(|name| bench.component(name).id).collect::<BTreeSet<_>>());
        let new = renumbered(bench.circuit(), order, only.as_ref());
        for new in &new {
            assert_eq!(bench.component(&new.from).id, new.component);
        }
        new.into_iter().map(|new| format!("{} {}", new.from, new.to)).collect::<Vec<_>>()
    };
    let expected = ["R5 R1", "C7 C1", "R9 R3", "U3 U1", "U1 U2", "R1 R4"];
    assert_eq!(told(NumberOrder::Rows, None), expected, "in the order in which they are read, without R2, which stays");
    assert_eq!(told(NumberOrder::Rows, Some(&["R9", "R1"])), ["R9 R1", "R1 R3"], "R2 and R5 keep their numbers");
    assert_eq!(told(NumberOrder::Rows, Some(&["R5"])), ["R5 R3"]);
    assert_eq!(told(NumberOrder::Rows, Some(&[])), [""; 0]);
}

#[test]
fn t_draft_11_only_those_that_are_named_get_other_numbers() {
    let before = two_pages();
    let mut bench = before.clone();
    bench.change(&[renumber(NumberOrder::Rows, Some(&["R9", "r1", &before.component("U1").id.to_string()]))]);
    let expected = ["C7 C7", "R1 R3", "R2 R2", "R5 R5", "R9 R1", "U1 U1", "U3 U3"];
    assert_eq!(names(&before, &bench), expected);

    let missing = DocError::NotFound { what: "component", id: "R77".into() };
    assert_eq!(bench.draft(&[renumber(NumberOrder::Rows, Some(&["R77"]))]), Err(DraftError::Refused(missing)));
    let empty = refused("edits[0].components", "must not be empty");
    assert_eq!(bench.draft(&[renumber(NumberOrder::Rows, Some(&[]))]), Err(empty));
}

/// Going down and to the right, less than 5.08 mm is the same row or column.
#[test]
fn t_draft_11_a_row_ends_where_something_stands_much_lower() {
    for (down, expected) in [(3_810, ["R1 R1", "R2 R2"]), (5_080, ["R1 R2", "R2 R1"])] {
        let left = (50_800, 101_600 - down);
        let before = placed(&[("R", "R1", &[(0, left)]), ("R", "R2", &[(0, (76_200, 101_600))])]);
        let mut bench = before.clone();
        bench.change(&[renumber(NumberOrder::Rows, None)]);
        assert_eq!(names(&before, &bench), expected, "{down} µm lower");
    }
}

#[test]
fn t_draft_11_names_change_places_and_everything_follows_them() {
    let row = |names: [&'static str; 3]| {
        let mut sample = Sample::new().with("R", &names).connect("VIN", &[(names[0], "1"), (names[2], "2")]);
        let setup = json!({
            "sources": [{ "name": "supply", "plus": { "pin": "R2.2" }, "gives": { "voltage": { "type": "constant", "value": 5 } } }],
            "calculation": { "type": "at_rest" },
        });
        let setup = serde_json::from_value(setup).expect("this is a test setup");
        let setup = SavedSetup { id: TestSetupId::new(), name: "At rest".into(), setup, shown: vec![] };
        sample.circuit.test_setups.push(Arc::new(setup));
        Bench::new(sample)
    };
    let before = row(["R2", "R3", "R1"]);
    let mut bench = before.clone();
    bench.change(&[renumber(NumberOrder::Rows, None)]);
    assert_eq!(names(&before, &bench), ["R1 R3", "R2 R1", "R3 R2"], "around in a circle");
    assert_eq!((before.pins_on("VIN"), bench.pins_on("VIN")), ("R1.2 R2.1".into(), "R1.1 R3.2".into()));
    let setup = serde_json::to_value(&bench.circuit().test_setups[0].setup).expect("it can be written");
    assert_eq!(setup["sources"][0]["plus"], json!({ "pin": "R1.2" }), "a test setup follows its component");
}

#[test]
fn t_draft_11_names_without_a_number_stay() {
    let place = |column: i64| -> [(usize, At); 1] { [(0, (25_400 * column, 101_600))] };
    let before = placed(&[
        ("R", "LOGO", &place(1)),
        ("R", "R07", &place(2)),
        ("R", "r3", &place(3)),
        ("R", "R_SENSE2", &place(4)),
        ("R", "R12A", &place(5)),
        ("R", "R4", &[]),
        ("R", "R20", &[]),
    ]);
    let mut bench = before.clone();
    bench.change(&[renumber(NumberOrder::Rows, None)]);
    let expected = ["LOGO LOGO", "R07 R1", "R12A R12A", "R20 R4", "R4 R3", "R_SENSE2 R_SENSE1", "r3 r2"];
    assert_eq!(names(&before, &bench), expected, "small and large letters count together, those on no page come last");
}
