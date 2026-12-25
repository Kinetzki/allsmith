//! What cannot go where a step wants it, and what the refusal says about it.

use std::sync::Arc;

use allsmith_circuit_drafter::{CircuitStep, DraftError};
use allsmith_doc_model::DocError;
use allsmith_electronics_model::*;

use crate::common::*;

const R2_1: At = (76_200, 105_410);

fn with(wires: &[(At, At)]) -> Bench {
    let mut bench = Bench::new(sample());
    bench.draw(wires.iter().copied());
    bench
}

fn place(component: &str, page: Option<PageId>, at: Option<At>) -> CircuitStep {
    CircuitStep::Place { component: component.into(), unit: 1, page, at: at.map(point), turn: None, mirrored: None }
}

#[test]
fn t_elec_04_nothing_moves_onto_another_net() {
    let foreign = [((40_640, 110_490), (60_960, 110_490))];
    let bench = with(&foreign);
    let wire = bench.wire_between(foreign[0].0, foreign[0].1);
    let on_wire = "would touch the wire from (40.64, 110.49) to (60.96, 110.49) at (50.8, 110.49), which would connect \
                   them";
    let cases = [
        ("a pin on a wire", vec!["R1"], (0, 5_080), format!("R1.1 {on_wire}")),
        (
            "a pin on another",
            vec!["R1"],
            (25_400, 7_620),
            "R1.2 would touch R2.1 at (76.2, 105.41), which would connect them".into(),
        ),
        (
            "a wire on a pin",
            vec![wire.as_str()],
            (0, -5_080),
            "the wire from (40.64, 110.49) to (60.96, 110.49) would touch R1.1 at (50.8, 105.41), which would connect \
             them"
                .into(),
        ),
    ];
    for (case, items, by, reason) in cases {
        let refusal = refused("edits[0].by", &reason);
        assert_eq!(bench.draft(&[move_by(&items, by)]), Err(refusal), "{case}");
    }
    let at = Some((50_800, 106_680));
    assert_eq!(bench.draft(&[place("R1", None, at)]), Err(refused("edits[0].at", &format!("R1.1 {on_wire}"))));
    let both = move_by(&["R1", &wire], (0, -10_160));
    assert!(bench.draft(&[both]).is_ok(), "what moves together keeps its distance");
}

#[test]
fn t_elec_04_a_pin_that_no_wire_can_reach_stays() {
    // Whichever way a wire leaves the new place of the pin, it runs into the end of one of these.
    let (x, y) = (50_800, 130_810);
    let ends = [(-400, 0), (400, 0), (0, -400), (0, 400)];
    let mut bench = with(&ends.map(|(dx, dy)| ((x + dx, y + dy), (x + 2 * dx + dy, y + 2 * dy + dx))));
    bench.draw(run(&[R1_1, (50_800, 120_650), (76_200, 120_650), R2_1]));
    let refusal = refused("edits[0].by", "there is no room for the wire of R1.1");
    assert_eq!(bench.draft(&[move_by(&["R1"], (0, 25_400))]), Err(refusal));
    let nets = bench.connected();
    bench.change(&[move_by(&["R1"], (0, 26_670))]);
    assert_eq!(bench.connected(), nets, "one grid step further");
}

#[test]
fn a_step_can_name_only_what_stands_on_a_page() {
    let bench = Bench::new(sample());
    let wire = WireId::new();
    let (r1, pin) = (bench.component("R1").id, "is a pin, which goes with its symbol and never on its own");
    let refusal = |reason: &str| refused("edits[0].items[0]", reason);
    let missing = |what, id: String| DraftError::Refused(DocError::NotFound { what, id });
    let cases = [
        (format!("pin:{r1}:1"), refusal(pin)),
        (format!("unit:{r1}:2"), refusal("unit 2 of R1 stands on no page")),
        (format!("value:{r1}:2"), refusal("unit 2 of R1 stands on no page")),
        ("wire:1".to_owned(), refusal("`wire:1` names nothing on a page")),
        (format!("wire:{wire}"), missing("wire", wire.to_string())),
        ("R7".to_owned(), missing("component", "R7".into())),
    ];
    for (item, error) in cases {
        assert_eq!(bench.draft(&[move_by(&[&item], (0, 1_270))]), Err(error.clone()), "moving {item}");
        assert_eq!(bench.draft(&[delete(&[&item])]), Err(error), "deleting {item}");
    }
    for step in [move_by(&[], (0, 1_270)), delete(&[])] {
        assert_eq!(bench.draft(&[step]), Err(refused("edits[0].items", "must not be empty")));
    }
}

#[test]
fn a_move_needs_a_point_to_turn_around_and_ends_on_the_page() {
    let bench = Bench::new(sample());
    for (turn, mirrored) in [(Turn::Quarter, false), (Turn::None, true)] {
        let CircuitStep::Move { items, by, .. } = move_by(&["R1"], (0, 0)) else { panic!("it is a move") };
        let step = CircuitStep::Move { items, by, turn, mirrored, around: None };
        assert_eq!(bench.draft(&[step]), Err(refused("edits[0].around", "is needed for turning and mirroring")));
    }
    let far = refused("edits[0].by", "must be within 2000 mm of the origin");
    assert_eq!(bench.draft(&[move_by(&["R1"], (3_000_000, 0))]), Err(far));
}

#[test]
fn what_is_there_already_needs_no_command() {
    let bench = with(&[(R1_2, (60_960, 97_790))]);
    let stands = CircuitStep::Place {
        component: "r1".into(),
        unit: 1,
        page: Some(bench.first_page().id),
        at: Some(bench.place("R1").at),
        turn: Some(Turn::None),
        mirrored: Some(false),
    };
    let steps =
        [move_by(&["R1", "U1"], (0, 0)), turn(&["R1"], Turn::None, false, (1_270, 0)), place("R1", None, None), stands];
    for step in steps {
        assert_eq!(bench.draft(std::slice::from_ref(&step)), Ok(vec![]), "{step:?}");
    }
}

fn with_second_page(mut bench: Bench) -> (Bench, PageId) {
    let id = PageId::new();
    Arc::make_mut(&mut bench.project.circuits[0]).pages.push(Arc::new(Page::new(id, "Sensors")));
    (bench, id)
}

#[test]
fn a_unit_goes_to_another_page_unless_something_drawn_holds_it() {
    let (mut bench, sensors) = with_second_page(Bench::new(sample().connect("SDA", &[("R1", "1"), ("U1", "3")])));
    let nets = bench.connected();
    let id = bench.component("R1").id.to_string();
    bench.change(&[place(&id, Some(sensors), Some((25_400, 25_400)))]);
    let expected = UnitPlace { page: sensors, at: point((25_400, 25_400)), ..bench.place("R2") };
    assert_eq!((bench.place("R1"), bench.connected()), (expected, nets), "a name reaches every page");

    let to_sensors = |component: &str| [place(component, Some(sensors), None)];
    let (bench, sensors) = with_second_page(with(&[(R1_2, (60_960, 97_790))]));
    let to_page = |component: &str| [place(component, Some(sensors), None)];
    let reason = "R1.2 is connected by a wire, which has to be deleted";
    assert_eq!(bench.draft(&to_page("R1")), Err(refused("edits[0].page", reason)));
    assert!(bench.draft(&to_page("R2")).is_ok());
    let elsewhere = refused("edits[0].page", "is not a page of this circuit");
    assert_eq!(bench.draft(&to_sensors("R2")), Err(elsewhere));
}

#[test]
fn wires_between_its_own_pins_go_along_to_another_page() {
    let around: Vec<_> = run(&[R1_1, (60_960, 105_410), (60_960, 97_790), R1_2]).collect();
    let (mut bench, sensors) = with_second_page(with(&around));
    let nets = bench.connected();
    bench.change(&[place("R1", Some(sensors), None)]);
    let wires = bench.circuit().pages.iter().map(|page| page.wires.len()).collect::<Vec<_>>();
    assert_eq!((wires, bench.connected()), (vec![0, 3], nets));
}
