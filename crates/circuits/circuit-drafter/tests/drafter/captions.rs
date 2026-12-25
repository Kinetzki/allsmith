//! T-DRAFT-05: the reference and the value of a component are moved, turned, hidden and put back on their own.

use std::sync::Arc;

use allsmith_circuit_drafter::CircuitStep;
use allsmith_electronics_model::*;

use crate::common::*;

/// Where a text of a unit stands on the page.
fn stands(bench: &Bench, reference: &str, unit: u16, caption: Caption) -> TextPlace {
    let component = bench.component(reference);
    let symbol = bench.project.catalog().symbol(component.symbol).expect("the project has the symbol");
    let place = component.units.iter().find(|place| place.unit == unit).expect("the unit stands on a page");
    place.caption(caption, symbol).on_page(&place.frame(), place.turn).upright()
}

fn text(bench: &Bench, reference: &str, unit: u16, caption: Caption) -> String {
    format!("{caption}:{}:{unit}", bench.component(reference).id)
}

/// The circuit as if no text of a unit had ever been moved.
fn without_texts(bench: &Bench) -> Circuit {
    let mut circuit = bench.circuit().clone();
    for place in circuit.components.iter_mut().flat_map(|component| &mut Arc::make_mut(component).units) {
        (place.reference_text, place.value_text) = (None, None);
    }
    circuit
}

fn with_r1(turn: Turn, mirrored: bool) -> Bench {
    let mut bench = Bench::new(sample().connect("SDA", &[("R1", "1"), ("U1", "3")]));
    let r1 = &mut Arc::make_mut(&mut bench.project.circuits[0]).components[1];
    let r1 = Arc::make_mut(r1);
    assert_eq!(r1.reference, "R1");
    (r1.units[0].turn, r1.units[0].mirrored) = (turn, mirrored);
    bench
}

#[test]
fn t_draft_05_a_text_moves_alone_and_then_goes_along_with_its_symbol() {
    let turns = [Turn::None, Turn::Quarter, Turn::Half, Turn::ThreeQuarters];
    for (turn, mirrored) in turns.into_iter().flat_map(|turn| [(turn, false), (turn, true)]) {
        let case = format!("{turn:?}, mirrored: {mirrored}");
        let mut bench = with_r1(turn, mirrored);
        let before = bench.circuit().clone();
        let (reference, value) = (text(&bench, "R1", 1, Caption::Reference), stands(&bench, "R1", 1, Caption::Value));
        let stood = stands(&bench, "R1", 1, Caption::Reference);

        bench.change(&[move_by(&[&reference], (3_810, -1_270))]);
        let put = stands(&bench, "R1", 1, Caption::Reference);
        assert_eq!(put, TextPlace { at: stood.at + Point::um(3_810, -1_270), ..stood }, "{case}");
        assert_eq!(stands(&bench, "R1", 1, Caption::Value), value, "{case}: the other one stays");
        assert_eq!(without_texts(&bench), before, "{case}: nothing else changes");

        let around = bench.place("R1").at;
        let (there, by) = ((around.x / 1_000, around.y / 1_000), Point::um(12_700, 25_400));
        bench.change(&[turn_and_move(&["R1"], Turn::Quarter, true, there, (12_700, 25_400))]);
        let along = Frame::on_page(around + by, Turn::Quarter, true).point(put.at - around);
        assert_eq!(stands(&bench, "R1", 1, Caption::Reference).at, along, "{case}");
    }
}

#[test]
fn t_draft_05_a_text_that_moves_with_its_symbol_moves_once() {
    let mut alone = with_r1(Turn::Quarter, false);
    let texts = Caption::ALL.map(|caption| text(&alone, "R1", 1, caption));
    let unit = format!("unit:{}:1", alone.component("R1").id);
    let mut together = [alone.clone(), alone.clone()];
    alone.change(&[move_by(&["R1"], (2_540, 0))]);
    for (bench, name) in together.iter_mut().zip(["R1", &unit]) {
        bench.change(&[move_by(&[&texts[0], name, &texts[1]], (2_540, 0))]);
        assert_eq!(bench.component("R1"), alone.component("R1"));
    }
}

#[test]
fn t_draft_05_a_text_is_turned_around_a_point_and_never_stands_on_its_head() {
    let mut bench = with_r1(Turn::None, false);
    let name = text(&bench, "R1", 1, Caption::Reference);
    let stood = stands(&bench, "R1", 1, Caption::Reference);
    let around = (50_800, 101_600);
    for quarters in 1..=4 {
        bench.change(&[turn(&[&name], Turn::Quarter, false, around)]);
        let place = stands(&bench, "R1", 1, Caption::Reference);
        let turned = Frame::new(point(around), Angle::from_degrees(90 * quarters));
        assert_eq!(place.at, turned.point(stood.at - point(around)));
        assert_eq!(place.angle, Angle::from_degrees(if quarters % 2 == 1 { 90 } else { 0 }));
    }
    assert_eq!(stands(&bench, "R1", 1, Caption::Reference), stood);
}

#[test]
fn t_draft_05_a_text_is_hidden_shown_and_put_back() {
    let mut bench = with_r1(Turn::ThreeQuarters, true);
    let value = text(&bench, "R1", 1, Caption::Value);
    let first = stands(&bench, "R1", 1, Caption::Value);
    let before = bench.circuit().clone();
    let place = |at: Option<At>, turn, hidden, reset| CircuitStep::PlaceText {
        component: "R1".into(),
        unit: 1,
        which: Caption::Value,
        at: at.map(point),
        turn,
        hidden,
        reset,
    };

    bench.change(&[place(Some((55_880, 104_140)), Some(Turn::Quarter), None, false)]);
    let put = stands(&bench, "R1", 1, Caption::Value);
    let angle = Angle::from_degrees(90);
    assert_eq!((put.at, put.angle, put.hidden), (point((55_880, 104_140)), angle, false));
    bench.change(&[delete(&[&value])]);
    assert_eq!(stands(&bench, "R1", 1, Caption::Value), TextPlace { hidden: true, ..put });
    assert_eq!(without_texts(&bench), before, "the component stays with its nets");
    bench.change(&[place(None, None, Some(false), false)]);
    assert_eq!(stands(&bench, "R1", 1, Caption::Value), put);
    bench.change(&[place(None, None, Some(true), true)]);
    assert_eq!(stands(&bench, "R1", 1, Caption::Value), TextPlace { hidden: true, ..first });
    bench.change(&[place(None, None, None, true)]);
    assert_eq!(*bench.circuit(), before);

    let nothing =
        [place_text("R1", Caption::Value), place(Some((0, 0)), None, None, false), place(None, None, None, true)];
    assert_eq!(bench.draft(&nothing), Ok(vec![]), "it has never been moved");
}

#[test]
fn t_draft_05_every_unit_has_texts_of_its_own() {
    let mut bench = Bench::empty();
    bench.library.symbols.push(gates());
    bench.change(&[add([part("Device:Gates")])]);
    let references = |bench: &Bench| [1, 2, 3].map(|unit| stands(bench, "U1", unit, Caption::Reference).at);
    let before = references(&bench);
    let second = text(&bench, "U1", 2, Caption::Reference);
    bench.change(&[move_by(&[&second], (0, 2_540))]);
    let up = Point::um(0, 2_540);
    assert_eq!(references(&bench), [before[0], before[1] + up, before[2]]);
    bench.change(&[delete(&[&second, "U1"])]);
    assert!(bench.circuit().components.is_empty(), "its texts are not in the way");
}

#[test]
fn a_text_can_only_be_placed_where_its_unit_stands() {
    let bench = Bench::new(sample());
    let CircuitStep::PlaceText { which, at, turn, hidden, reset, .. } = place_text("R1", Caption::Value) else {
        panic!("it places a text")
    };
    let second = CircuitStep::PlaceText { component: "R1".into(), unit: 2, which, at, turn, hidden, reset };
    assert_eq!(bench.draft(&[second]), Err(refused("edits[0].unit", "unit 2 of R1 stands on no page")));
    let far = CircuitStep::PlaceText {
        component: "R1".into(),
        unit: 1,
        which,
        at: Some(Point::um(3_000_000, 0)),
        turn,
        hidden,
        reset,
    };
    assert_eq!(bench.draft(&[far]), Err(refused("edits[0].at", "must be within 2000 mm of the origin")));
}
