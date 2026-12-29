//! What the user chooses from before a board goes to JLCPCB, and what becomes of the choice.

use std::sync::Arc;

use allsmith_electronics_model::{
    testing::{Sample, header},
    *,
};
use allsmith_electronics_state::FootprintOwner;
use allsmith_fabrication_writer::{FabricationError, JlcpcbKind, jlcpcb_kinds};

use crate::{
    bench::{Bench, circuit_of, named, placed},
    jlcpcb::{order, with_fields},
};

fn kinds(bench: &Bench, sample: Option<&Sample>) -> Vec<JlcpcbKind> {
    jlcpcb_kinds(&bench.state(), sample.map(circuit_of).as_ref())
}

/// A row of the list as text, with the parts that the user solders in brackets.
fn row(JlcpcbKind { value, package, number, parts }: &JlcpcbKind) -> String {
    let parts = parts.iter().map(|part| match part.is_soldered {
        true => part.reference.clone(),
        false => format!("({})", part.reference),
    });
    [value, package, number.as_deref().unwrap_or("-"), &parts.collect::<Vec<_>>().join(" ")].join(" | ")
}

fn rows(bench: &Bench, sample: Option<&Sample>) -> Vec<String> {
    kinds(bench, sample).iter().map(row).collect()
}

/// The user solders these.
fn leave_out(sample: &mut Sample, references: &[&str]) {
    for component in &mut sample.circuit.components {
        if references.contains(&&*component.reference) {
            Arc::make_mut(component).presence.in_placement = false;
        }
    }
}

/// In a list of JLCPCB, whose lines each name one or several.
fn listed(lines: &[String], cell: usize) -> Vec<String> {
    let named = lines[1..].iter().flat_map(|line| line.split('"').nth(cell).unwrap().split(','));
    let mut named: Vec<_> = named.map(str::to_owned).collect();
    named.sort();
    named
}

#[test]
fn t_fab_15_a_kind_has_one_value_footprint_and_order_number() {
    let mut sample = Sample::new().with("C", &["C10", "C3", "C2", "C1"]).with("R", &["J2", "J1", "R1"]);
    let number = [("LCSC", "C1525")];
    for (index, value, fields) in [
        (0, "100n", &number[..]),
        (1, "100n", &[]),
        (2, "100n", &number),
        (3, "100n", &number),
        (4, "Motors", &[]),
        (5, "Motors", &[]),
        (6, "", &[]),
    ] {
        with_fields(&mut sample, index, value, fields);
    }
    leave_out(&mut sample, &["C2", "J1", "J2"]);
    let mut bench = placed(&sample);
    let of_another_size = bench.footprints.iter_mut().find(|placed| placed.reference == "R1").unwrap();
    of_another_size.footprint = Arc::new(named("R_0402"));
    let expected = [
        "100n | R_0603 | C1525 | C1 (C2) C10",
        "100n | R_0603 | - | C3",
        "Motors | R_0603 | - | (J1) (J2)",
        " | R_0402 | - | R1",
    ];
    assert_eq!(rows(&bench, Some(&sample)), expected);

    let order = order(&bench, Some(&sample)).unwrap();
    let to_buy = [r#""100n","C1,C10","R_0603","C1525""#, r#""100n","C3","R_0603","""#, r#""","R1","R_0402","""#];
    assert_eq!(order.to_buy[1..], to_buy, "the same kinds, as far as JLCPCB solders them");
    assert_eq!(listed(&order.places, 1), ["C1", "C10", "C3", "R1"]);
    assert_eq!(order.by_hand, ["C2", "J1", "J2"]);
}

#[test]
fn t_fab_15_each_list_goes_by_the_names_that_stand_in_it() {
    let mut sample = Sample::new().with("C", &["C1", "C10", "C3"]);
    for (index, value) in [(0, "100n"), (1, "100n"), (2, "10u")] {
        with_fields(&mut sample, index, value, &[]);
    }
    leave_out(&mut sample, &["C1"]);
    let bench = placed(&sample);
    assert_eq!(rows(&bench, Some(&sample)), ["100n | R_0603 | - | (C1) C10", "10u | R_0603 | - | C3"]);
    let to_buy = [r#""10u","C3","R_0603","""#, r#""100n","C10","R_0603","""#];
    assert_eq!(order(&bench, Some(&sample)).unwrap().to_buy[1..], to_buy);
}

#[test]
fn t_fab_15_the_list_has_only_parts_that_somebody_solders() {
    let mut sample = Sample::new().with("R", &["R1", "R2", "R3", "R4"]);
    leave_out(&mut sample, &["R1", "R2", "R3", "R4"]);
    Arc::make_mut(&mut sample.circuit.components[1]).fitted = false;
    Arc::make_mut(&mut sample.circuit.components[2]).presence.in_bill = false;
    let mut bench = placed(&sample);
    bench.footprints[3].is_placed = false;
    let loose = LooseId::new();
    for (reference, id) in [("J7", loose), ("", LooseId::new()), ("REF**", LooseId::new())] {
        let part = bench.place(reference, header("Pins_1x02"), 30.0, 15.0);
        (part.owner, part.presence.in_placement) = (FootprintOwner::Loose(id), false);
    }
    let parts: Vec<_> = kinds(&bench, Some(&sample)).into_iter().flat_map(|kind| kind.parts).collect();
    let found: Vec<_> = parts.iter().map(|part| (&*part.reference, &*part.item, part.is_soldered)).collect();
    let [of_r1, of_j7] = [format!("component:{}", sample.id_of("R1")), format!("loose:{loose}")];
    assert_eq!(found, [("J7", &*of_j7, false), ("R1", &*of_r1, false)]);
    assert_eq!(order(&bench, Some(&sample)).unwrap().by_hand, ["J7", "R1"]);
}

#[test]
fn t_fab_15_a_board_from_which_everything_is_left_out_still_gets_its_files() {
    let mut sample = Sample::new().with("R", &["R1", "R2"]);
    leave_out(&mut sample, &["R1", "R2"]);
    let order = order(&placed(&sample), Some(&sample)).unwrap();
    assert_eq!((order.to_buy.len(), order.places.len()), (1, 1), "only the heads");
    assert_eq!(order.by_hand, ["R1", "R2"]);
    assert_eq!(kinds(&Bench::new(2), None), [], "nothing to choose on an empty board");
}

/// JLCPCB's limit is one for a line of its list.
#[test]
fn t_fab_15_a_kind_is_never_split() {
    let mut bench = Bench::new(2);
    for number in 1..=201 {
        bench.place(&format!("R{number}"), named("R_0603"), 10.0, 10.0);
    }
    let kinds = kinds(&bench, None);
    assert_eq!((kinds.len(), kinds[0].parts.len()), (1, 201));
    assert_eq!(order(&bench, None).unwrap().to_buy.len(), 3);
}

#[test]
fn t_fab_15_a_wrong_turn_matters_only_where_jlcpcb_solders() {
    let mut sample = Sample::new().with("R", &["U1", "U2"]);
    with_fields(&mut sample, 1, "", &[("JLCPCB turn", "left")]);
    let refused = FabricationError::NotATurn { reference: "U2".into(), written: "left".into() };
    assert_eq!(order(&placed(&sample), Some(&sample)).err(), Some(refused));
    assert_eq!(rows(&placed(&sample), Some(&sample)), [" | R_0603 | - | U1 U2"], "the user can still choose");
    leave_out(&mut sample, &["U2"]);
    assert_eq!(order(&placed(&sample), Some(&sample)).unwrap().by_hand, ["U2"]);
}
