use std::sync::Arc;

use allsmith_electronics_model::{testing::Sample, *};
use allsmith_electronics_state::PageItem;

use crate::support::{
    around, assert_near, assert_reads, mm,
    pages::{PEN, first_page},
    piece, strokes,
};

const SIZE: f64 = 1.27;

/// How far a name begins or ends from its place. KiCad leaves room for a part of the pen, and its font a border around
/// every letter, which it counts in 21st parts of the size.
fn room(border: f64) -> f64 {
    PEN / 1.52 + border / 21.0 * SIZE - PEN / 2.0
}

/// How far letters stand above their wire: the text by parts of its size, its letters by what KiCad leaves free below
/// a line, less the piece by which they hang below it.
fn above_wire() -> f64 {
    let text = 0.15 * SIZE + SIZE / 8.0;
    let letters = 0.17 * SIZE + 0.052 * PEN - SIZE / 21.0 - PEN / 2.0;
    text + letters
}

#[test]
fn names_run_away_from_the_end_of_their_wire() {
    let (before_r, after_t, above) = (room(5.0), room(2.0), above_wire());
    // Which two sides of the box around the name are known: left, bottom, right and top.
    let cases = [
        (Turn::None, [Some(before_r), Some(above), None, None]),
        (Turn::Quarter, [None, Some(before_r), Some(-above), None]),
        (Turn::Half, [None, Some(above), Some(-after_t), None]),
        (Turn::ThreeQuarters, [None, None, Some(-above), Some(-after_t)]),
    ];
    for (turn, sides) in cases {
        let mut sample = Sample::new();
        let label = Label { id: LabelId::new(), net: "RESET".into(), at: mm(50.0, 60.0), turn };
        sample.page().labels.push(Arc::new(label.clone()));
        let drawn = strokes(piece(&first_page(&sample), "labels"), &PageItem::Label(label.id).to_string());
        let [left, bottom, right, top] = around(&drawn);
        let found = [left - 50.0, bottom - 60.0, right - 50.0, top - 60.0];
        let is_near = found.iter().zip(sides).all(|(found, side)| side.is_none_or(|side| (found - side).abs() < 1e-4));
        assert!(is_near, "{turn:?}: {found:?} instead of {sides:?}");

        let is_upright = matches!(turn, Turn::Quarter | Turn::ThreeQuarters);
        let angle = Angle::from_degrees(if is_upright { 90 } else { 0 });
        assert_reads(&drawn, "RESET", angle, TextStyle::PAGE);
    }
}

#[test]
fn a_net_at_a_pin_stands_at_the_end_of_its_wire() {
    let sample = Sample::new().with("MCU", &["U1"]).connect("SDA", &[("U1", "3")]);
    let scene = first_page(&sample);
    let item = PageItem::Pin { component: sample.id_of("U1"), number: "3".into() }.to_string();
    let (end, line) = (25.4 - 7.62 - 2.54, 101.6 + 2.54);
    assert_near(&strokes(piece(&scene, "pins/wires"), &item), &[[25.4 - 7.62, line, end, line, PEN]]);
    let [_, bottom, right, _] = around(&strokes(piece(&scene, "pins/nets"), &item));
    // It runs to the left, away from the pin, so it ends with an A, which has a border of 2 parts.
    assert_near(&[[right, bottom]], &[[end - room(2.0), line + above_wire()]]);
}
