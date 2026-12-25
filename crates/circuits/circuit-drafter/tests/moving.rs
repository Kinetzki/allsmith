//! What moves takes its wires along, and every pin keeps its net.

mod common;

use std::{slice, sync::Arc};

use allsmith_circuit_drafter::CircuitStep;
use allsmith_electronics_model::{testing::Sample, *};

use common::*;

const R2_1: At = (76_200, 105_410);
const U1_5: At = (27_940, 93_980);
/// From `R1.1` to `R2.1`.
const TOP: [At; 4] = [R1_1, (50_800, 120_650), (76_200, 120_650), R2_1];
/// From `R1.2` to `U1.5`.
const BELOW: [At; 4] = [R1_2, (50_800, 90_170), (27_940, 90_170), U1_5];
/// They hang at `R2.2`.
const OTHERS: [(At, At); 2] = [((76_200, 97_790), (88_900, 97_790)), ((82_550, 97_790), (82_550, 90_170))];

fn wired() -> Bench {
    let mut bench = Bench::new(sample());
    bench.draw(run(&TOP).chain(run(&BELOW)).chain(OTHERS));
    bench
}

/// `R2` stands below `R1`, so that `R2.1` lies on `R1.2`.
fn stacked() -> Bench {
    let mut bench = Bench::new(Sample::new().with("R", &["R1", "R2"]));
    bench.stand("R1", (50_800, 101_600));
    bench.stand("R2", (50_800, 93_980));
    bench
}

/// Wires that have not changed keep their names, and all run along the axes.
fn assert_others_stay(before: &Bench, after: &Bench, case: &str) {
    let line = |wire: &Wire| (wire.from.min(wire.to), wire.from.max(wire.to));
    for wire in &after.first_page().wires {
        assert!(wire.from.x == wire.to.x || wire.from.y == wire.to.y, "{case}: {wire:?} is slanted");
        let same = before.first_page().wires.iter().find(|other| line(other) == line(wire));
        assert!(same.is_none_or(|same| same.id == wire.id), "{case}: {wire:?} is drawn anew");
    }
}

#[test]
fn t_elec_04_wires_follow_at_right_angles_and_others_stay() {
    let beside = |points: [At; 2], rest: &[At; 4]| [points[0], points[1], rest[2], rest[3]];
    let cases = [
        (
            "by one grid step along its wires",
            move_by(&["R1"], (0, 1_270)),
            beside([(50_800, 106_680), (50_800, 120_650)], &TOP),
            beside([(50_800, 99_060), (50_800, 90_170)], &BELOW),
        ),
        (
            "by one grid step across them",
            move_by(&["R1"], (1_270, 0)),
            beside([(52_070, 105_410), (52_070, 120_650)], &TOP),
            beside([(52_070, 97_790), (52_070, 90_170)], &BELOW),
        ),
        (
            "both ways at once",
            move_by(&["R1"], (-5_080, 2_540)),
            beside([(45_720, 107_950), (45_720, 120_650)], &TOP),
            beside([(45_720, 100_330), (45_720, 90_170)], &BELOW),
        ),
        (
            "turned by 90°",
            turn(&["R1"], Turn::Quarter, false, (50_800, 101_600)),
            beside([(46_990, 101_600), (46_990, 120_650)], &TOP),
            beside([(54_610, 101_600), (54_610, 90_170)], &BELOW),
        ),
        (
            "mirrored at a line beside it",
            turn(&["R1"], Turn::None, true, (53_340, 0)),
            beside([(55_880, 105_410), (55_880, 120_650)], &TOP),
            beside([(55_880, 97_790), (55_880, 90_170)], &BELOW),
        ),
        (
            "mirrored, so that two pins swap their places",
            turn(&["U1"], Turn::None, true, (25_400, 101_600)),
            TOP,
            [R1_2, (50_800, 90_170), (22_860, 90_170), (22_860, 93_980)],
        ),
    ];
    for (case, step, top, below) in cases {
        let before = wired();
        let mut bench = before.clone();
        bench.change(&[step]);
        assert_eq!(bench.connected(), before.connected(), "{case}");
        assert_eq!(bench.wires(), ordered(run(&top).chain(run(&below)).chain(OTHERS)), "{case}");
        assert_others_stay(&before, &bench, case);
    }
}

#[test]
fn t_elec_04_pins_that_change_sides_get_their_wires_around_the_symbol() {
    let before = wired();
    for (case, by) in [("turned by 180°", Turn::Half), ("turned by 270°", Turn::ThreeQuarters)] {
        let mut bench = before.clone();
        bench.change(&[turn(&["R1"], by, false, (50_800, 101_600))]);
        assert_eq!(bench.connected(), before.connected(), "{case}");
        assert_others_stay(&before, &bench, case);
        let wires = bench.wires();
        assert!(OTHERS.iter().all(|other| wires.contains(&ordered([*other])[0])), "{case}");
        assert!(wires.len() <= 2 * 4 + OTHERS.len(), "{case}: {wires:?}");
    }
}

#[test]
fn t_elec_04_a_pin_that_lay_on_another_gets_a_wire() {
    let cases: [(&str, CircuitStep, &[At]); 4] = [
        ("up", move_by(&["R1"], (0, 1_270)), &[R1_2, (50_800, 99_060)]),
        ("aside", move_by(&["R1"], (1_270, 0)), &[R1_2, (52_070, 97_790)]),
        ("the lower one", move_by(&["R2"], (0, -2_540)), &[(50_800, 95_250), R1_2]),
        (
            "turned by 90°",
            turn(&["R1"], Turn::Quarter, false, (50_800, 101_600)),
            &[R1_2, (54_610, 97_790), (54_610, 101_600)],
        ),
    ];
    for (case, step, way) in cases {
        let (mut bench, nets) = (stacked(), stacked().connected());
        bench.change(&[step]);
        assert_eq!(bench.connected(), nets, "{case}");
        assert_eq!(bench.wires(), ordered(run(way)), "{case}");
    }
    let mut bench = stacked();
    bench.change(&[move_by(&["R1", "R2"], (2_540, -3_810))]);
    assert_eq!((bench.wires(), bench.connected()), (vec![], stacked().connected()), "both together");
}

#[test]
fn t_elec_04_there_and_back_leaves_everything_as_it_was() {
    for (case, before) in [("wires", wired()), ("a pin on another", stacked())] {
        for by in [(0, 1_270), (1_270, 0), (0, -1_270), (-5_080, 2_540), (12_700, 5_080)] {
            let (there, back) = (move_by(&["R1"], by), move_by(&["R1"], (-by.0, -by.1)));
            assert_eq!(before.draft(&[there.clone(), back.clone()]), Ok(vec![]), "{case}, by {by:?}, in one change");
            let mut bench = before.clone();
            for _ in 0..3 {
                bench.change(slice::from_ref(&there));
                bench.change(slice::from_ref(&back));
            }
            assert_eq!(bench.wires(), before.wires(), "{case}, by {by:?}");
            assert_eq!(bench.place("R1"), before.place("R1"), "{case}, by {by:?}");
        }
    }
}

#[test]
fn a_wire_moves_across_itself_and_takes_its_neighbours_along() {
    let mut bench = wired();
    let label = Label { id: LabelId::new(), net: "SDA".into(), at: point((63_500, 120_650)), turn: Turn::None };
    bench.page().labels = vec![Arc::new(label)];
    let (nets, middle) = (bench.connected(), bench.wire_between(TOP[1], TOP[2]));
    bench.change(&[move_by(&[&middle], (3_810, 2_540))]);
    let top = [TOP[0], (50_800, 123_190), (76_200, 123_190), TOP[3]];
    assert_eq!(bench.wires(), ordered(run(&top).chain(run(&BELOW)).chain(OTHERS)));
    assert_eq!(bench.first_page().labels[0].at, point((63_500, 123_190)), "its name goes along");
    assert_eq!((bench.pins_on("SDA"), bench.connected()), ("R1.1 R2.1".into(), nets));
}

#[test]
fn everything_goes_to_the_place_that_the_step_names() {
    let mut bench = Bench::new(sample());
    let ground = bench.project.symbols.iter().find(|symbol| symbol.name == "GND").unwrap().id;
    let (around, by) = ((12_700, 25_400), (63_500, 50_800));
    let style = TextStyle { horizontal: Horizontal::Left, ..TextStyle::PAGE };
    let place = |x, y| TextPlace { at: point((x, y)), angle: Angle::ZERO, style, hidden: false };
    let text = PageText { id: MarkId::new(), text: "Power".into(), place: place(30_480, 25_400) };
    let label = Label { id: LabelId::new(), net: "SDA".into(), at: point((20_320, 30_480)), turn: Turn::None };
    let supply = Supply {
        id: SupplyId::new(),
        symbol: ground,
        net: "GND".into(),
        at: point((33_020, 40_640)),
        turn: Turn::Quarter,
        mirrored: true,
    };
    let names = [format!("text:{}", text.id), format!("label:{}", label.id), format!("supply:{}", supply.id)];
    let page = bench.page();
    page.wires = vec![wire((20_320, 30_480), (25_400, 30_480))];
    (page.labels, page.supplies, page.texts) = (vec![Arc::new(label)], vec![Arc::new(supply)], vec![Arc::new(text)]);
    let names = [&names[..], &[bench.wire_between((20_320, 30_480), (25_400, 30_480)), "R1".into()]].concat();
    let items: Vec<&str> = names.iter().map(String::as_str).collect();
    let before = bench.place("R1");

    bench.change(&[turn_and_move(&items, Turn::Quarter, true, around, by)]);
    let around = point(around);
    let frame = Frame::on_page(around + point(by), Turn::Quarter, true);
    let goal = |at: At| frame.point(point(at) - around);
    let page = bench.first_page();
    // To the right, then a quarter turn, then mirrored: up.
    assert_eq!((page.labels[0].at, page.labels[0].turn), (goal((20_320, 30_480)), Turn::Quarter));
    assert_eq!((page.texts[0].place.at, page.texts[0].place.angle), (goal((30_480, 25_400)), Angle::from_degrees(90)));
    assert_eq!(page.wires[0].from, goal((20_320, 30_480)));
    assert_eq!(page.wires[0].to, goal((25_400, 30_480)));
    let place = bench.place("R1");
    for shown in [Point::ORIGIN, point((0, 3_810)), point((1_016, -2_540))] {
        assert_eq!(place.frame().point(shown), frame.point(before.frame().point(shown) - around), "of R1");
        let supply = &page.supplies[0];
        let was = Frame::on_page(point((33_020, 40_640)), Turn::Quarter, true).point(shown);
        assert_eq!(supply.frame().point(shown), frame.point(was - around), "of the supply symbol");
    }
}
