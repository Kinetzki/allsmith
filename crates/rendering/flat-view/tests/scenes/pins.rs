use allsmith_electronics_model::{testing::Sample, *};
use allsmith_electronics_state::PageItem;

use crate::support::{
    around, assert_near, mm, names,
    pages::{PEN, component, first_page, symbol},
    piece, strokes,
};

#[test]
fn pins_look_like_their_shape() {
    use PinShape::*;
    // The pin comes from the left, ends at the body at (10, 10) and is 5.08 mm long.
    let whole = [10.0, 10.0, 4.92, 10.0, PEN];
    let shortened = [8.73, 10.0, 4.92, 10.0, PEN];
    let clock = [[10.0, 10.635, 10.635, 10.0, PEN], [10.635, 10.0, 10.0, 9.365, PEN]];
    let low_input = [[8.73, 10.0, 8.73, 11.27, PEN], [8.73, 11.27, 10.0, 10.0, PEN]];
    let cases: [(PinShape, Vec<[f64; 5]>, bool); 9] = [
        (Line, vec![whole], false),
        (Inverted, vec![shortened], true),
        (Clock, vec![whole, clock[0], clock[1]], false),
        (InvertedClock, vec![shortened, clock[0], clock[1]], true),
        (InputLow, vec![whole, low_input[0], low_input[1]], false),
        (ClockLow, vec![whole, clock[0], clock[1], low_input[0], low_input[1]], false),
        (EdgeClockHigh, vec![whole, clock[0], clock[1], low_input[0], low_input[1]], false),
        (OutputLow, vec![whole, [10.0, 11.27, 8.73, 10.0, PEN]], false),
        (NonLogic, vec![whole, [9.365, 9.365, 10.635, 10.635, PEN], [9.365, 10.635, 10.635, 9.365, PEN]], false),
    ];
    for (shape, expected, has_bubble) in cases {
        let mut sample = Sample::new().with("R", &["R1"]);
        let r = symbol(&mut sample, "R");
        let pin = Pin {
            at: mm(-5.08, 0.0),
            turn: Turn::None,
            length: Length::from_um(5080),
            shape,
            ..r.units[0].pins[0].clone()
        };
        r.units[0].pins = vec![pin];
        component(&mut sample, "R1").units[0].at = mm(10.0, 10.0);
        let scene = first_page(&sample);
        let item = PageItem::Pin { component: sample.id_of("R1"), number: "1".into() }.to_string();
        let drawn = strokes(piece(&scene, "pins/lines"), &item);
        let (lines, bubble) = drawn.split_at(expected.len());
        assert_near(lines, &expected);
        assert_eq!(!bubble.is_empty(), has_bubble, "{shape:?}");
        for [x, y, ..] in bubble {
            assert!(((x - 9.365).hypot(y - 10.0) - 0.635).abs() < 1e-5, "{shape:?}: {x} {y}");
        }
    }
}

#[test]
fn a_pin_that_must_stay_unconnected_ends_in_a_cross() {
    let mut sample = Sample::new().with("R", &["R1"]);
    let pins = &mut symbol(&mut sample, "R").units[0].pins;
    pins.truncate(1);
    pins[0].kind = PinKind::NotConnected;
    let scene = first_page(&sample);
    let item = PageItem::Pin { component: sample.id_of("R1"), number: "1".into() }.to_string();
    let expected = [
        [25.4, 104.14, 25.4, 105.41, PEN],
        [25.019, 105.029, 25.781, 105.791, PEN],
        [25.019, 105.791, 25.781, 105.029, PEN],
    ];
    assert_near(&strokes(piece(&scene, "pins/lines"), &item), &expected);
}

/// Numbers and names of a pin that points to each side, as KiCad places them.
#[test]
fn texts_of_pins_stand_beside_and_inside() {
    // Into the symbol: to the right, up, to the left, down. The body is 10.16 mm wide, the names begin 0.508 mm inside.
    let cases = [
        (Turn::None, mm(-7.62, 0.0), [-6.35, 0.9906], [-4.572, 0.0], false),
        (Turn::Quarter, mm(0.0, -7.62), [-0.9906, -6.35], [0.0, -4.572], true),
        (Turn::Half, mm(7.62, 0.0), [6.35, 0.9906], [4.572, 0.0], false),
        (Turn::ThreeQuarters, mm(0.0, 7.62), [-0.9906, 6.35], [0.0, 4.572], true),
    ];
    for (turn, at, number, name, is_upright) in cases {
        let mut sample = Sample::new().with("R", &["R1"]);
        let r = symbol(&mut sample, "R");
        let pin = &r.units[0].pins[0];
        let pin = Pin { name: "OUT".into(), at, turn, length: Length::from_um(2540), ..pin.clone() };
        r.units[0].pins = vec![pin];
        component(&mut sample, "R1").units[0].at = mm(100.0, 100.0);
        let scene = first_page(&sample);
        let item = PageItem::Pin { component: sample.id_of("R1"), number: "1".into() }.to_string();

        let [left, bottom, right, top] = around(&strokes(piece(&scene, "pins/numbers"), &item));
        let middle = [(left + right) / 2.0 - 100.0, (bottom + top) / 2.0 - 100.0];
        assert!((middle[0] - number[0]).hypot(middle[1] - number[1]) < 0.15, "{turn:?}: number at {middle:?}");
        assert_eq!(top - bottom < right - left, is_upright, "{turn:?}: a 1 is higher than wide, also when it lies");

        let [left, bottom, right, top] = around(&strokes(piece(&scene, "pins/names"), &item));
        assert_eq!(top - bottom > right - left, is_upright, "{turn:?}: a word is wider than high");
        let nearest = [name[0] + 100.0, name[1] + 100.0];
        let gap = match turn {
            Turn::None => left - nearest[0],
            Turn::Quarter => bottom - nearest[1],
            Turn::Half => nearest[0] - right,
            Turn::ThreeQuarters => nearest[1] - top,
        };
        // KiCad leaves room for a part of the pen, and its font a border around every letter: 4 of 21 parts of the size
        // in front of an O, 2 behind a T.
        let border = if matches!(turn, Turn::None | Turn::Quarter) { 4.0 } else { 2.0 };
        let expected = PEN / 1.52 + border / 21.0 * 1.27 - PEN / 2.0;
        assert!((gap - expected).abs() < 1e-4, "{turn:?}: the name begins {gap} mm from its place");
    }
}

#[test]
fn names_without_an_offset_stand_above_the_pin_and_numbers_below() {
    let mut sample = Sample::new().with("MCU", &["U1"]);
    symbol(&mut sample, "MCU").pin_labels.name_offset = Length::ZERO;
    let scene = first_page(&sample);
    let item = PageItem::Pin { component: sample.id_of("U1"), number: "3".into() }.to_string();
    let line = 101.6 + 2.54;
    let [_, name_bottom, ..] = around(&strokes(piece(&scene, "pins/names"), &item));
    let [.., number_top] = around(&strokes(piece(&scene, "pins/numbers"), &item));
    assert!(name_bottom > line + 0.1 && number_top < line - 0.1, "{name_bottom} {number_top}");
}

#[test]
fn what_a_symbol_hides_is_not_drawn() {
    let mut sample = Sample::new().with("MCU", &["U1"]).connect("GND", &[("U1", "2")]);
    let mcu = symbol(&mut sample, "MCU");
    mcu.pin_labels = PinLabels { numbers: false, names: false, ..PinLabels::default() };
    mcu.reference_text.hidden = true;
    mcu.value_text.hidden = true;
    mcu.units[0].pins.iter_mut().for_each(|pin| pin.hidden = true);
    let scene = first_page(&sample);
    // The name belongs to the circuit, not to the symbol.
    assert_eq!(names(&scene), ["paper", "symbols/bodies", "symbols/lines", "pins/wires", "pins/nets"]);
}
