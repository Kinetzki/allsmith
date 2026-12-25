//! Several pins at the same place.

use allsmith_electronics_model::{testing::Sample, *};
use allsmith_electronics_state::PageItem;

use crate::support::{
    around, counted,
    pages::{PEN, component, first_page, pen_strokes, symbol},
    piece, strokes,
};

const LEFT: (Point, Turn) = (Point::um(-7620, 0), Turn::None);
const TOP: (Point, Turn) = (Point::um(0, 7620), Turn::ThreeQuarters);
const BOTTOM: (Point, Turn) = (Point::um(0, -7620), Turn::Quarter);

/// A component whose only pins have these numbers and are all at the same place. They are 2.54 mm long.
fn stacked(numbers: &[&str], (at, turn): (Point, Turn)) -> Sample {
    let mut sample = Sample::new().with("R", &["R1"]);
    let pins = &mut symbol(&mut sample, "R").units[0].pins;
    let pin = Pin { name: "GND".into(), at, turn, length: Length::from_um(2540), ..pins[0].clone() };
    *pins = numbers.iter().map(|number| Pin { number: (*number).into(), ..pin.clone() }).collect();
    sample
}

fn middle(sample: &Sample) -> [f64; 2] {
    sample.circuit.by_reference("R1").expect("the component is there").units[0].at.mm()
}

fn pin(sample: &Sample, number: &str) -> String {
    PageItem::Pin { component: sample.id_of("R1"), number: number.into() }.to_string()
}

/// The box around the middle of lines, seen from the middle of the component.
fn seen_from_component(sample: &Sample, lines: &[[f64; 5]]) -> [f64; 4] {
    let [x, y] = middle(sample);
    let [left, bottom, right, top] = around(lines);
    [left + PEN / 2.0 - x, bottom + PEN / 2.0 - y, right - PEN / 2.0 - x, top - PEN / 2.0 - y]
}

#[track_caller]
fn assert_close(found: [f64; 4], expected: [f64; 4], tolerance: f64, what: &str) {
    let is_close = found.iter().zip(expected).all(|(a, b)| (a - b).abs() < tolerance);
    assert!(is_close, "{what}: {found:?} instead of {expected:?}");
}

/// The places are those in the picture that KiCad exports of such a symbol.
#[test]
fn several_numbers_stand_in_a_column_between_braces() {
    let cases = [
        (
            (LEFT, "the name inside"),
            vec![
                ("1", [-6.7128, 3.9036, -5.9871, 5.1736]),
                ("15", [-7.3176, 2.2526, -5.3824, 3.5226]),
                ("38", [-7.3781, 0.6016, -5.3824, 1.8716]),
            ],
            [-8.5173, 1.1811, -4.1827, 5.3297],
        ),
        (
            (LEFT, "the name beside"),
            vec![
                ("1", [-6.7128, -1.7606, -5.9871, -0.4906]),
                ("15", [-7.3176, -3.4116, -5.3824, -2.1416]),
                ("38", [-7.3781, -5.0626, -5.3824, -3.7926]),
            ],
            [-8.5173, -4.4831, -4.1827, -0.3345],
        ),
        (
            (TOP, "the name inside"),
            vec![("10", [-3.5226, 5.3825, -2.2526, 7.3177]), ("11", [-1.8716, 5.3825, -0.6016, 7.3177])],
            [-3.6787, 4.1827, -1.1811, 8.5173],
        ),
        (
            (TOP, "the name beside"),
            vec![("10", [0.4906, 5.3825, 1.7606, 7.3177]), ("11", [2.1416, 5.3825, 3.4116, 7.3177])],
            [0.3345, 4.1827, 2.8321, 8.5173],
        ),
        (
            (BOTTOM, "the name inside"),
            vec![
                ("2", [-6.8246, -6.7732, -5.5546, -5.987]),
                ("3", [-5.1736, -6.7732, -3.9036, -5.987]),
                ("4", [-3.583, -6.7127, -2.2526, -5.9266]),
                ("5", [-1.8716, -6.7127, -0.6016, -5.987]),
            ],
            [-6.9807, -7.9125, -1.1811, -4.7875],
        ),
        (
            (BOTTOM, "the name beside"),
            vec![
                ("2", [0.4906, -6.7732, 1.7606, -5.987]),
                ("3", [2.1416, -6.7732, 3.4116, -5.987]),
                ("4", [3.7322, -6.7127, 5.0626, -5.9266]),
                ("5", [5.4436, -6.7127, 6.7136, -5.987]),
            ],
            [0.3345, -7.9125, 6.1341, -4.7875],
        ),
    ];
    for ((place, name), expected, braces) in cases {
        let numbers: Vec<&str> = expected.iter().map(|(number, _)| *number).collect();
        let mut sample = stacked(&numbers, place);
        if name == "the name beside" {
            symbol(&mut sample, "R").pin_labels.name_offset = Length::ZERO;
        }
        let scene = first_page(&sample);
        let drawn = piece(&scene, "pins/numbers");
        for (number, expected) in &expected {
            let lines = strokes(drawn, &pin(&sample, number));
            let case = format!("{number} at {place:?}, {name}");
            assert_close(seen_from_component(&sample, &lines[..pen_strokes(number)]), *expected, 1e-3, &case);
        }
        let of_first = strokes(drawn, &pin(&sample, numbers[0]));
        let around_all = &of_first[pen_strokes(numbers[0])..];
        assert_eq!(around_all.len(), 8, "each brace has four lines");
        let case = format!("braces at {place:?}, {name}");
        assert_close(seen_from_component(&sample, around_all), braces, 0.015, &case);
    }
}

#[test]
fn a_brace_has_its_tip_outside() {
    let sample = stacked(&["1", "15", "38"], LEFT);
    let scene = first_page(&sample);
    let drawn = strokes(piece(&scene, "pins/numbers"), &pin(&sample, "1"));
    let [x, y] = middle(&sample);
    let right_brace = [[-4.606, 5.3297], [-4.3944, 5.3297], [-4.1827, 3.2554], [-4.3944, 1.1811], [-4.606, 1.1811]];
    let found = &drawn[drawn.len() - 4..];
    for (line, ends) in found.iter().zip(right_brace.windows(2)) {
        let expected = [ends[0][0] + x, ends[0][1] + y, ends[1][0] + x, ends[1][1] + y];
        let [x1, y1, x2, y2, _] = *line;
        assert_close([x1, y1, x2, y2], expected, 0.015, "a line of the brace");
    }
}

#[test]
fn numbers_that_fit_on_the_pin_stand_in_one_line() {
    // As KiCad shows them on the screen. In what it exports, a single line is 4.25 mil further away from the pin.
    for (name_offset, expected) in [(508, [5.8359, 2.5277, 11.944, 4.342]), (0, [5.8359, 0.5466, 11.944, 2.3609])] {
        let mut sample = stacked(&["E5", "J6"], (Point::um(12_700, 2540), Turn::Half));
        let r = symbol(&mut sample, "R");
        r.pin_labels.name_offset = Length::from_um(name_offset);
        r.units[0].pins.iter_mut().for_each(|pin| pin.length = Length::from_um(7620));
        let scene = first_page(&sample);
        let drawn = piece(&scene, "pins/numbers");
        let [first, second] = ["E5", "J6"].map(|number| strokes(drawn, &pin(&sample, number)));
        assert_close(seen_from_component(&sample, &[&first[..], &second].concat()), expected, 1e-3, "[E5,J6]");
        assert_eq!((first.len(), second.len()), (pen_strokes("[E5]"), pen_strokes(",J6")));
        let [left, _, right, _] = seen_from_component(&sample, &second);
        assert!(left > 8.7 && right < 11.7, "the second number stands on the right: {left} to {right}");
    }
}

#[test]
fn a_column_stays_on_its_side_of_the_symbol() {
    let away = 2.8321;
    let cases = [
        (Turn::None, false, [-6.35, away]),
        (Turn::Quarter, false, [-away, -6.35]),
        (Turn::Half, false, [6.35, -away]),
        (Turn::ThreeQuarters, false, [away, 6.35]),
        (Turn::None, true, [6.35, away]),
        (Turn::Quarter, true, [away, -6.35]),
        (Turn::Half, true, [-6.35, -away]),
        (Turn::ThreeQuarters, true, [-away, 6.35]),
    ];
    for (turn, mirrored, middle) in cases {
        let mut sample = stacked(&["1", "15", "38"], LEFT);
        let unit = &mut component(&mut sample, "R1").units[0];
        (unit.turn, unit.mirrored) = (turn, mirrored);
        let scene = first_page(&sample);
        let drawn = piece(&scene, "pins/numbers");
        let [left, bottom, right, top] = seen_from_component(&sample, &strokes(drawn, &pin(&sample, "15")));
        let found = [(left + right) / 2.0, (bottom + top) / 2.0];
        let is_near = (found[0] - middle[0]).hypot(found[1] - middle[1]) < 0.1;
        assert!(is_near, "{turn:?}, mirrored: {mirrored}: {found:?} instead of {middle:?}");

        // The first number stands above the others, or left of them.
        let [first_left, .., first_top] = seen_from_component(&sample, &strokes(drawn, &pin(&sample, "1")));
        let is_upright = matches!(turn, Turn::Quarter | Turn::ThreeQuarters);
        assert!(if is_upright { first_left < left - 1.6 } else { first_top > top + 1.6 }, "{turn:?}, {mirrored}");
    }
}

#[test]
fn pins_at_the_same_place_share_everything_but_their_numbers() {
    let mut sample = stacked(&["1", "15", "38", "7", "8"], LEFT);
    let pins = &mut symbol(&mut sample, "R").units[0].pins;
    pins[3].name = "EP".into();
    pins[4].hidden = true;
    let ground = PinUse::net("GND".into());
    component(&mut sample, "R1").pins = [
        ("1".into(), ground.clone()),
        ("15".into(), ground),
        ("38".into(), PinUse::net("SHIELD".into())),
        ("7".into(), PinUse::Unused),
        ("8".into(), PinUse::Unused),
    ]
    .into();
    let of_pins = counted(&first_page(&sample)).into_iter().filter(|((name, _), _)| name.starts_with("pins/"));
    let expected = [
        ("pins/lines", "1", 1),
        ("pins/lines", "7", 1),
        ("pins/wires", "1", 1),
        ("pins/wires", "38", 1),
        ("pins/nets", "1", pen_strokes("GND")),
        ("pins/nets", "38", pen_strokes("SHIELD")),
        ("pins/unused", "7", 2),
        ("pins/names", "1", pen_strokes("GND")),
        ("pins/names", "7", pen_strokes("EP")),
        ("pins/numbers", "1", pen_strokes("1") + 8),
        ("pins/numbers", "15", pen_strokes("15")),
        ("pins/numbers", "38", pen_strokes("38")),
        ("pins/numbers", "7", pen_strokes("7")),
    ];
    let expected = expected.map(|(name, number, count)| ((name.to_owned(), pin(&sample, number)), (count, 0)));
    assert_eq!(of_pins.collect::<Vec<_>>(), {
        let mut expected = expected.to_vec();
        expected.sort();
        expected
    });
}
