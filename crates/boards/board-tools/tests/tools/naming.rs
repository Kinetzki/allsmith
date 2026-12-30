//! T-BTOOL-10 and T-BTOOL-11: places for the names of components on the print.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use allsmith_board_tools::{BoardTool, Outcome, ToolError, work_out};
use allsmith_copper_geometry::{
    distance,
    testing::{long, mm, placed, rectangle, size},
};
use allsmith_electronics_model::{
    Angle, BoardEdit, Bounds, Caption, Layer, LayerText, Patch, Side, TextPlace, TextStyle, testing::chip,
};
use allsmith_electronics_state::{BoardItem, BoardState, PlacedFootprint};

use crate::bench::{Bench, found, names, room, sentences};

/// What a resistor's name has to its middle if it stands above it.
const ABOVE: f64 = 1.25;

fn all() -> BoardTool {
    BoardTool::PlaceNames { components: Vec::new() }
}

/// Seen from the footprint, in the usual size.
fn name_at(x: f64, y: f64) -> Option<TextPlace> {
    Some(TextPlace { at: mm(x, y), angle: Angle::ZERO, style: TextStyle::BOARD, hidden: false })
}

/// Its pads reach 1.225 mm to either side and 0.475 mm up and down. Its name lies on them.
fn resistor<'a>(bench: &'a mut Bench, reference: &str, at: [f64; 2]) -> &'a mut PlacedFootprint {
    let own = placed(chip("0603"), mm(at[0], at[1]), 0, Side::Front);
    bench.scene.footprint(PlacedFootprint { reference: reference.into(), reference_place: name_at(0.0, 0.0), ..own });
    Arc::make_mut(bench.scene.footprints.last_mut().expect("one was just set down"))
}

/// Something large between two corners, without a name of its own on the print.
fn module(bench: &mut Bench, reference: &str, [left, bottom]: [f64; 2], [right, top]: [f64; 2]) {
    let middle = [f64::midpoint(left, right), f64::midpoint(bottom, top)];
    let placed = bench.component(reference, [right - left, top - bottom], middle);
    placed.reference_place = name_at(0.0, 0.0).map(|place| TextPlace { hidden: true, ..place });
}

/// Where the reference of a component stands on the board, in millimetres.
fn place_of(state: &BoardState, reference: &str) -> [f64; 2] {
    found(state, reference).caption(Caption::Reference).place.at.into()
}

fn caption_of(state: &BoardState, reference: &str) -> BoardItem {
    BoardItem::Caption { caption: Caption::Reference, owner: found(state, reference).owner }
}

/// A name as it is printed.
struct Printed<'a> {
    of: &'a PlacedFootprint,
    text: LayerText,
    strokes: Vec<Patch>,
}

fn printed(state: &BoardState) -> Vec<Printed<'_>> {
    let both = state.footprints.iter().flat_map(|of| Caption::ALL.map(|caption| (of.as_ref(), of.caption(caption))));
    let shown = both.filter(|(_, text)| !text.place.hidden && matches!(text.layer, Layer::Print(_)));
    let names = shown.map(|(of, text)| Printed { of, strokes: text.patches(&of.reference, &of.value), text });
    names.filter(|name| !name.strokes.is_empty()).collect()
}

fn nearest(a: &[Patch], b: &[Patch]) -> f64 {
    a.iter().flat_map(|a| b.iter().map(move |b| distance(a, b))).fold(f64::INFINITY, f64::min) / 1e6
}

/// What keeps the names from being read. It goes by every stroke instead of the rectangles that the tool goes by.
fn faults(state: &BoardState) -> Vec<String> {
    let names = printed(state);
    let mut faults = Vec::new();
    for (index, Printed { of, text, strokes }) in names.iter().enumerate() {
        let mut fault = |what: String| faults.push(format!("{}: {what}", of.reference));
        let style = text.place.style;
        if style.size.height < long(1.0) || style.pen < long(0.15) || text.place.angle.is_on_its_head() {
            fault(format!("{style:?} at {} degrees", f64::from(text.place.angle)));
        }
        let side = if text.layer == Layer::Print(Side::Front) { Side::Front } else { Side::Back };
        for other in state.footprints.iter().map(AsRef::as_ref) {
            let pads = other.pads().filter(|pad| pad.layers.contains(Layer::Copper(side.copper())));
            let gap = nearest(strokes, &pads.flat_map(|pad| pad.copper).collect::<Vec<_>>());
            if gap < 0.15 {
                fault(format!("{gap} mm from a pad of {}", other.reference));
            }
            let body = [Patch::polygon(room(state, &other.reference).corners().to_vec())];
            if other.side == side && other.footprint.name != "0603" && nearest(strokes, &body) == 0.0 {
                fault(format!("below {}", other.reference));
            }
        }
        for other in names[index + 1..].iter().filter(|other| other.text.layer == text.layer) {
            let gap = nearest(strokes, &other.strokes);
            if gap < 0.15 {
                fault(format!("{gap} mm from the name of {}", other.of.reference));
            }
        }
        let Bounds { min, max } = Bounds::around(strokes).expect("it has strokes");
        if min.x.min(min.y) < 200_000 || max.x.max(max.y) > 99_800_000 {
            fault(format!("from {min:?} to {max:?}, but the edge lies at 0 and 100"));
        }
    }
    faults
}

/// The board with its names placed. There is nothing more to do a second time.
fn with_names_placed(bench: &Bench) -> (BoardState, Outcome) {
    let (after, outcome) = bench.used(&all());
    assert_eq!(faults(&after), Vec::<String>::new());
    let again = work_out(&after, &bench.scene.copper(), &all(), &|| true).unwrap();
    assert!(again.edits.is_empty() && again.done.is_empty(), "{again:?}");
    (after, outcome)
}

/// What the letters of a name cover is not quite as far to the left as to the right of its place.
fn is_at([x, y]: [f64; 2], expected: [f64; 2]) -> bool {
    (x - expected[0]).abs() < 0.3 && (y - expected[1]).abs() < 0.1
}

#[test]
fn t_btool_10_names_leave_pads_and_one_another() {
    let mut bench = Bench::new();
    let resistors = [("R1", 30.0), ("R10", 37.0), ("R2", 33.0)];
    for (reference, x) in resistors {
        resistor(&mut bench, reference, [x, 50.0]);
    }
    let (after, outcome) = with_names_placed(&bench);
    for (reference, x) in resistors {
        let place = place_of(&after, reference);
        assert!(is_at(place, [x, 50.0 + ABOVE]), "{reference} at {place:?}");
    }
    assert_eq!(outcome.summary, ["3 names placed where they can be read"]);
    assert_eq!(outcome.done, ["R1", "R2", "R10"].map(|reference| caption_of(&after, reference)));
    assert!(outcome.left_out.is_empty(), "{outcome:?}");
}

#[test]
fn t_btool_10_a_name_that_can_be_read_stays() {
    let mut bench = Bench::new();
    let beside = name_at(3.0, 0.3);
    resistor(&mut bench, "R1", [30.0, 50.0]).reference_place = beside;
    resistor(&mut bench, "R2", [50.0, 50.0]);
    // Whoever reads this one takes it for the name of the module that it stands next to.
    resistor(&mut bench, "R3", [70.0, 50.0]).reference_place = name_at(0.0, 2.7);
    module(&mut bench, "U1", [68.0, 53.5], [72.0, 57.5]);
    let (after, outcome) = with_names_placed(&bench);
    assert_eq!(found(&after, "R1").reference_place, beside);
    assert!(is_at(place_of(&after, "R3"), [70.0, 50.0 + ABOVE]), "{:?}", place_of(&after, "R3"));
    assert_eq!(outcome.summary, ["2 names placed where they can be read", "1 name can be read already"]);
}

#[test]
fn t_btool_10_names_stand_along_turned_components_on_both_sides() {
    let mut bench = Bench::new();
    for (index, angle) in [0, 30, 90, 180, 270].into_iter().enumerate() {
        for (letter, side) in [("R", Side::Front), ("C", Side::Back)] {
            let placed = resistor(&mut bench, &format!("{letter}{index}"), [20.0 + 12.0 * index as f64, 50.0]);
            (placed.side, placed.angle) = (side, Angle::from_degrees(angle));
        }
    }
    let (after, outcome) = with_names_placed(&bench);
    assert_eq!(outcome.done.len(), 10);
    let angle = |reference| f64::from(found(&after, reference).caption(Caption::Reference).place.angle);
    assert_eq!([angle("R0"), angle("R1"), angle("R3")], [0.0, 30.0, 0.0]);
    // Those on the back are in nobody's way on the front.
    for reference in ["R0", "C0"] {
        assert!(is_at(place_of(&after, reference), [20.0, 50.0 + ABOVE]), "{:?}", place_of(&after, reference));
    }
}

#[test]
fn t_btool_10_names_keep_to_the_board() {
    let mut bench = Bench::new();
    let cutout = rectangle([48.0, 51.0], [52.0, 53.0]);
    bench.scene.edge(&rectangle([0.0, 0.0], [100.0, 100.0]), &[&cutout]);
    let resistors = [("R1", [50.0, 98.9]), ("R2", [50.0, 50.0])];
    for (reference, at) in resistors {
        resistor(&mut bench, reference, at);
    }
    let (after, _) = with_names_placed(&bench);
    for (reference, [x, y]) in resistors {
        let place = place_of(&after, reference);
        assert!(is_at(place, [x, y - ABOVE]), "{reference} at {place:?}");
    }
}

#[test]
fn t_btool_10_names_that_are_too_long_are_read_upwards() {
    let mut bench = Bench::new();
    module(&mut bench, "U1", [30.0, 30.0], [60.0, 48.5]);
    for index in 0..6 {
        let at = [40.0 + 1.6 * f64::from(index), 50.0];
        resistor(&mut bench, &format!("R10{index}"), at).angle = Angle::from_degrees(90);
    }
    let (after, outcome) = with_names_placed(&bench);
    assert_eq!(outcome.done.len(), 6, "{:?}", sentences(&outcome.left_out));
    let is_upwards = |name: &&Printed| name.text.place.angle == Angle::from_degrees(90);
    assert!(printed(&after).iter().filter(is_upwards).count() >= 3);
}

#[test]
fn t_btool_10_hidden_and_locked_names_stay() {
    let mut bench = Bench::new();
    let hidden = name_at(0.0, 0.0).map(|place| TextPlace { hidden: true, ..place });
    resistor(&mut bench, "R1", [30.0, 50.0]).reference_place = hidden;
    resistor(&mut bench, "R2", [50.0, 50.0]).is_locked = true;
    // Its name stands where that of R4 would go.
    let above = resistor(&mut bench, "R3", [70.0, 53.0]);
    (above.is_locked, above.reference_place) = (true, name_at(0.0, ABOVE - 3.0));
    resistor(&mut bench, "R4", [70.0, 50.0]);
    let (after, outcome) = bench.used(&all());
    let own = |reference| found(&after, reference).reference_place;
    assert_eq!([own("R1"), own("R2"), own("R3")], [hidden, name_at(0.0, 0.0), name_at(0.0, ABOVE - 3.0)]);
    assert!(is_at(place_of(&after, "R4"), [70.0, 50.0 - ABOVE]), "{:?}", place_of(&after, "R4"));
    assert_eq!(sentences(&outcome.left_out), ["R2 is locked, so its reference stays hard to read"]);
    assert_eq!(outcome.left_out[0].items, [caption_of(&after, "R2").to_string()]);
    assert_eq!(outcome.summary, ["1 name placed where it can be read", "1 name can be read already"]);
}

#[test]
fn t_btool_10_letters_get_as_large_as_a_print_needs() {
    let mut bench = Bench::new();
    let style = TextStyle { size: size(0.6, 0.8), pen: long(0.1), ..TextStyle::BOARD };
    let small = name_at(0.0, 1.5).map(|place| TextPlace { style, ..place });
    resistor(&mut bench, "R1", [50.0, 50.0]).reference_place = small;
    let (after, _) = with_names_placed(&bench);
    let style = TextStyle { size: size(0.75, 1.0), pen: long(0.15), ..style };
    assert_eq!(found(&after, "R1").reference_place, small.map(|place| TextPlace { style, ..place }));
}

#[test]
fn t_btool_10_references_and_values_keep_apart() {
    let mut bench = Bench::new();
    let placed = resistor(&mut bench, "R1", [50.0, 50.0]);
    Arc::make_mut(&mut placed.footprint).value_text.layer = Layer::Print(Side::Front);
    (placed.value, placed.value_place) = ("10k".into(), name_at(0.0, 0.0));
    let (after, outcome) = with_names_placed(&bench);
    let owner = found(&after, "R1").owner;
    assert_eq!(outcome.done, Caption::ALL.map(|caption| BoardItem::Caption { caption, owner }));
    let value = found(&after, "R1").caption(Caption::Value).place.at.into();
    assert!(is_at(place_of(&after, "R1"), [50.0, 50.0 + ABOVE]) && is_at(value, [50.0, 50.0 - ABOVE]), "{value:?}");
}

#[test]
fn t_btool_10_no_name_goes_below_another_component() {
    let mut bench = Bench::new();
    module(&mut bench, "U1", [40.0, 51.0], [60.0, 70.0]);
    resistor(&mut bench, "R1", [50.0, 50.0]);
    let (after, _) = with_names_placed(&bench);
    assert!(is_at(place_of(&after, "R1"), [50.0, 50.0 - ABOVE]), "{:?}", place_of(&after, "R1"));

    // Nobody sees this one before the module is taken off.
    resistor(&mut bench, "R2", [50.0, 65.0]);
    let (after, _) = bench.used(&all());
    assert!(is_at(place_of(&after, "R2"), [50.0, 65.0 + ABOVE]), "{:?}", place_of(&after, "R2"));
}

#[test]
fn t_btool_10_a_name_makes_room_for_another_one() {
    let mut bench = Bench::new();
    // Between these, the name of R2 can only stand above it, and that of R1 stands there.
    module(&mut bench, "U1", [30.0, 40.0], [48.4, 60.0]);
    module(&mut bench, "U2", [51.6, 40.0], [70.0, 60.0]);
    module(&mut bench, "U3", [48.4, 40.0], [51.6, 49.2]);
    resistor(&mut bench, "R1", [50.0, 52.9]).reference_place = name_at(0.0, -ABOVE);
    resistor(&mut bench, "R2", [50.0, 50.0]);
    let (after, outcome) = with_names_placed(&bench);
    assert_eq!(outcome.summary, ["2 names placed where they can be read"]);
    for (reference, y) in [("R1", 52.9), ("R2", 50.0)] {
        let place = place_of(&after, reference);
        assert!(is_at(place, [50.0, y + ABOVE]), "{reference} at {place:?}");
    }
}

#[test]
fn t_btool_10_what_finds_no_place_stays_and_is_named() {
    let mut bench = Bench::new();
    module(&mut bench, "U1", [30.0, 40.0], [48.4, 60.0]);
    module(&mut bench, "U2", [51.6, 40.0], [70.0, 60.0]);
    module(&mut bench, "U3", [48.4, 40.0], [51.6, 49.2]);
    module(&mut bench, "U4", [48.4, 50.8], [51.6, 60.0]);
    resistor(&mut bench, "R1", [50.0, 50.0]);
    let outcome = bench.work_out(&all()).unwrap();
    assert_eq!(sentences(&outcome.left_out), ["the reference of R1 finds no free place"]);
    assert_eq!(outcome.left_out[0].items, [caption_of(&bench.state(), "R1").to_string()]);
    assert!(outcome.edits.is_empty() && outcome.done.is_empty() && outcome.summary.is_empty(), "{outcome:?}");
}

#[test]
fn t_btool_10_only_names_of_the_chosen_components_move() {
    let mut bench = Bench::new();
    resistor(&mut bench, "R1", [30.0, 50.0]);
    resistor(&mut bench, "R2", [50.0, 50.0]);
    let of = |references: &[&str]| BoardTool::PlaceNames { components: names(references) };
    let (after, outcome) = bench.used(&of(&["r2"]));
    assert_eq!(found(&after, "R1").reference_place, name_at(0.0, 0.0));
    assert_eq!((outcome.done, outcome.left_out), (vec![caption_of(&after, "R2")], Vec::new()));
    let missing = bench.work_out(&of(&["R9"])).unwrap_err();
    assert_eq!(missing, ToolError::NotThere { what: "component", name: "R9".into() });
}

#[test]
fn t_btool_10_without_a_name_on_the_print_there_is_nothing_to_do() {
    let mut bench = Bench::new();
    module(&mut bench, "U1", [40.0, 40.0], [60.0, 60.0]);
    resistor(&mut bench, "R1", [110.0, 50.0]).is_placed = false;
    let outcome = bench.work_out(&all()).unwrap();
    assert_eq!(outcome.summary, ["No component shows its name on the print"]);
    assert!(outcome.edits.is_empty() && outcome.left_out.is_empty(), "{outcome:?}");
    let outcome = bench.work_out(&BoardTool::PlaceNames { components: names(&["U1"]) }).unwrap();
    assert_eq!(outcome.summary, ["None of these components shows its name on the print"]);
}

#[test]
fn t_btool_10_footprints_without_a_component_have_names_too() {
    let mut bench = Bench::new();
    let id = bench.loose("H1", [6.0, 6.0], [50.0, 50.0]);
    let (after, outcome) = with_names_placed(&bench);
    let [BoardEdit::Draw { loose, .. }] = &outcome.edits[..] else { panic!("{outcome:?}") };
    assert_eq!((loose[0].id, loose[0].at, loose[0].value_text), (id, mm(50.0, 50.0), None));
    assert_eq!(loose[0].reference_text, found(&after, "H1").reference_place);
}

#[test]
fn t_btool_11_nearly_all_names_of_a_large_board_find_a_place() {
    let mut bench = Bench::new();
    for index in 0..125 {
        let [column, row] = [index % 14, index / 14].map(f64::from);
        resistor(&mut bench, &format!("R{}", index + 1), [5.0 + 6.9 * column, 5.0 + 7.0 * row]);
    }
    // These lie so close together that there is no room between them.
    for index in 0..25 {
        let [column, row] = [index % 5, index / 5].map(f64::from);
        resistor(&mut bench, &format!("R{}", index + 126), [40.0 + 2.6 * column, 80.0 + 1.1 * row]);
    }
    let begin = Instant::now();
    let (after, outcome) = bench.used(&all());
    let took = begin.elapsed();
    assert!(took < Duration::from_secs(10), "it took {took:?}");
    let [placed, left_out] = [outcome.done.len(), outcome.left_out.len()];
    assert!(placed >= 135 && left_out > 0 && placed + left_out == 150, "{placed} placed, {left_out} left out");
    let stay = after.footprints.iter().filter(|placed| placed.reference_place == name_at(0.0, 0.0));
    let stay: Vec<_> =
        stay.map(|placed| format!("the reference of {} finds no free place", placed.reference)).collect();
    assert_eq!(sentences(&outcome.left_out), stay);

    let late = work_out(&bench.state(), &bench.scene.copper(), &all(), &|| false);
    assert_eq!(late, Err(ToolError::NotWanted));
}
