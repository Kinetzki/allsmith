//! T-BTOOL-04: what does not move, what overlaps, and what is meant by a name.

use std::sync::Arc;

use allsmith_board_tools::{AlignTo, BoardTool, work_out};
use allsmith_copper_geometry::testing::mm;
use allsmith_electronics_model::{Angle, BoardEdit, Side, TextPlace, TextStyle};

use crate::bench::{Bench, found, item, names, room, sentences};

fn align(references: &[&str]) -> BoardTool {
    BoardTool::Align { components: names(references), to: AlignTo::Column }
}

#[test]
fn t_btool_04_locked_ones_stay_and_overlaps_are_named() {
    let mut bench = Bench::new();
    bench.component("R1", [3.0, 1.5], [10.0, 50.0]);
    bench.component("R2", [3.0, 1.5], [20.0, 50.5]).is_locked = true;
    bench.component("R3", [3.0, 1.5], [30.0, 60.0]);
    // It is not among the chosen ones, and in the way of R3.
    bench.component("C1", [3.0, 1.5], [21.0, 60.0]);
    // These overlap already, and have nothing to do with it.
    bench.component("C2", [3.0, 1.5], [80.0, 80.0]);
    bench.component("C3", [3.0, 1.5], [80.0, 80.0]);
    let (after, outcome) = bench.used(&align(&["R1", "R2", "R3"]));
    assert_eq!(found(&after, "R2").at, mm(20.0, 50.5));
    assert_eq!(["R1", "R3"].map(|reference| found(&after, reference).at), [mm(20.0, 50.0), mm(20.0, 60.0)]);
    assert_eq!(sentences(&outcome.left_out), ["R2 is locked and stays where it is"]);
    assert_eq!(outcome.left_out[0].items, [item(&after, "R2").to_string()]);
    assert_eq!(sentences(&outcome.to_check), ["R1 and R2 overlap", "R3 and C1 overlap"], "what has moved comes first");
    assert_eq!(outcome.to_check[0].items, ["R1", "R2"].map(|reference| item(&after, reference).to_string()));
    assert_eq!(outcome.done, ["R1", "R3"].map(|reference| item(&after, reference)));
}

#[test]
fn t_btool_04_without_anything_to_do_there_is_no_edit() {
    let mut bench = Bench::new();
    bench.component("R1", [3.0, 1.5], [10.0, 50.0]).is_locked = true;
    bench.component("R2", [3.0, 1.5], [20.0, 40.0]).is_locked = true;
    let outcome = bench.work_out(&align(&["R1", "R2"])).unwrap();
    assert!(outcome.edits.is_empty() && outcome.done.is_empty(), "{outcome:?}");
    let locked = ["R1 is locked and stays where it is", "R2 is locked and stays where it is"];
    assert_eq!(sentences(&outcome.left_out), locked);

    let mut bench = Bench::new();
    bench.component("R1", [3.0, 1.5], [10.0, 50.0]);
    bench.component("R2", [3.0, 1.5], [10.0, 50.5]);
    let outcome = bench.work_out(&align(&["R1", "R2"])).unwrap();
    assert!(outcome.edits.is_empty() && outcome.left_out.is_empty(), "{outcome:?}");
    assert!(outcome.to_check.is_empty(), "they overlapped before, and nothing has moved: {outcome:?}");
}

#[test]
fn t_btool_04_one_beside_the_board_gets_a_place() {
    let mut bench = Bench::new();
    bench.component("R1", [3.0, 1.5], [10.0, 50.0]);
    bench.component("R2", [3.0, 1.5], [10.0, 40.0]).is_placed = false;
    let outcome = bench.work_out(&align(&["R1", "R2"])).unwrap();
    let [BoardEdit::Place { placement }] = &outcome.edits[..] else { panic!("{outcome:?}") };
    assert_eq!(placement.at, mm(10.0, 40.0));
}

#[test]
fn t_btool_04_all_else_about_a_component_stays_the_same() {
    let mut bench = Bench::new();
    let reference_place =
        Some(TextPlace { at: mm(1.0, 2.0), angle: Angle::from_degrees(90), style: TextStyle::BOARD, hidden: false });
    let own = bench.component("R1", [3.0, 1.5], [10.0, 50.0]);
    (own.side, own.angle, own.reference_place) = (Side::Back, Angle::from_degrees(30), reference_place);
    bench.component("R2", [3.0, 1.5], [20.0, 40.0]);
    let outcome = bench.work_out(&align(&["R1", "R2"])).unwrap();
    let Some(BoardEdit::Place { placement }) = outcome.edits.first() else { panic!("{outcome:?}") };
    assert_eq!((placement.side, placement.angle), (Side::Back, Angle::from_degrees(30)));
    assert_eq!((placement.reference_text, placement.value_text, placement.locked), (reference_place, None, false));
}

#[test]
fn t_btool_04_mounting_holes_can_be_arranged_as_well() {
    let mut bench = Bench::new();
    let [one, other] = [("H1", 10.0), ("H2", 14.0)].map(|(name, x)| bench.loose(name, [4.0, 4.0], [x, 20.0 + x]));
    bench.component("H1", [2.0, 2.0], [50.0, 50.0]);

    // The component is meant by the reference, and the hole by its item.
    let (after, _) = bench.used(&align(&["H1", "H2"]));
    assert_eq!(found(&after, "H2").at.x, 32_000_000);
    let (after, outcome) = bench.used(&align(&[&format!("loose:{one}"), &format!("loose:{other}")]));
    let [BoardEdit::Draw { loose, .. }] = &outcome.edits[..] else { panic!("{outcome:?}") };
    assert_eq!(
        loose.iter().map(|loose| (loose.id, loose.at.x)).collect::<Vec<_>>(),
        [(one, 12_000_000), (other, 12_000_000)]
    );
    assert_eq!(room(&after, "H2").center().x, 12_000_000);
}

#[test]
fn t_btool_04_names_that_fit_nothing_or_several_are_refused() {
    let mut bench = Bench::new();
    bench.component("R1", [3.0, 1.5], [10.0, 50.0]);
    bench.loose("H", [4.0, 4.0], [20.0, 20.0]);
    bench.loose("H", [4.0, 4.0], [30.0, 20.0]);
    let refused = |other: &str| bench.work_out(&align(&["R1", other])).unwrap_err().to_string();
    assert_eq!(refused("R9"), "R9 is not on this board");
    assert_eq!(refused("track:7"), "track:7 is not on this board");
    let gone = format!("component:{}", allsmith_electronics_model::ComponentId::new());
    assert_eq!(refused(&gone), format!("{gone} is not on this board"));
    let several = "several footprints are called H, so name one by its `item`, such as loose:<uuid>";
    assert_eq!(refused("H"), several);
}

#[test]
fn t_btool_04_without_a_courtyard_nothing_is_said_about_overlaps() {
    let mut bench = Bench::new();
    bench.component("R1", [3.0, 1.5], [10.0, 50.0]);
    let bare = bench.component("J1", [3.0, 1.5], [20.0, 40.0]);
    Arc::make_mut(&mut bare.footprint).drawings.clear();
    let state = bench.state();
    let outcome = work_out(&state, &align(&["R1", "J1"])).unwrap();
    assert_eq!(sentences(&outcome.not_judged), ["J1 has no courtyard, so nothing says what it overlaps"]);
}
