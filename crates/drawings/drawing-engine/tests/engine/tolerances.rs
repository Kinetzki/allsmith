//! How sizes are shown with what they may be off by, and how much room that takes.

use allsmith_doc_model::{
    Dimension, DimensionKind, DimensionTolerance, DisplayUnits, Fit, HoleDepth, HoleStyle, Point2, ViewDirection,
};
use allsmith_drawing_engine::render;
use allsmith_sheet_model::{DimensionOutcome, ViewOutcome};

use crate::{
    callouts::{callout, four_holes, hole},
    support::*,
};

const TENTH: DimensionTolerance = DimensionTolerance::Both { value: 0.1 };

fn limits(upper: f64, lower: f64) -> DimensionTolerance {
    DimensionTolerance::Limits { upper, lower }
}

fn fit(code: Fit) -> DimensionTolerance {
    DimensionTolerance::Fit { code }
}

fn shown_in(
    units: DisplayUnits,
    direction: ViewDirection,
    model: &Model,
    text_at: Point2,
    kind: DimensionKind,
    tolerance: DimensionTolerance,
) -> DimensionOutcome {
    let dimension = Dimension { tolerance: Some(tolerance), ..dimension(1, text_at, kind) };
    let drawing = drawing(vec![view(1, [0.0, 0.0], base(direction))], vec![dimension]);
    let sheet = render(&drawing, units, model, &FakeKernel::of(model)).unwrap();
    let ViewOutcome::Drawn { dimensions, .. } = &sheet.views[0].outcome else { panic!("{sheet:?}") };
    dimensions[0].outcome.clone()
}

fn wide(width: f64) -> Model {
    Model::part(block([width, 20.0, 10.0], 3.0))
}

fn sides(a: &str, b: &str) -> DimensionKind {
    distance(face_ref(a, &[]), face_ref(b, &[]))
}

#[test]
fn t_draw_22_a_size_is_shown_with_its_tolerance() {
    let width = || sides("left", "right");
    let round = || diameter(face_ref("hole", &[]));
    let corner = || angle(face_ref("front", &[]), face_ref("left", &[]));
    let (mm, inches) = (DisplayUnits::Millimeters, DisplayUnits::Inches);
    for (units, model, kind, tolerance, row, text) in [
        (mm, wide(40.0), width(), TENTH, "40 ±0.1", "40 ±0.1"),
        (mm, wide(12.3456), width(), TENTH, "12.346 ±0.1", "12.346 ±0.1"),
        (mm, wide(40.0), width(), limits(0.2, -0.1), "40 [+0.2|−0.1]", "40 +0.2/−0.1"),
        (mm, wide(40.0), width(), limits(0.0, -0.15), "40 [0|−0.15]", "40 0/−0.15"),
        (mm, wide(40.0), width(), limits(0.2, 0.05), "40 [+0.20|+0.05]", "40 +0.20/+0.05"),
        (mm, wide(40.0), width(), fit(Fit::HoleH7), "40 H7 ( [+0.025|0] )", "40 H7 (+0.025/0)"),
        (mm, wide(40.0), round(), fit(Fit::ShaftG6), "⌀6 g6 ( [−0.004|−0.012] )", "⌀6 g6 (−0.004/−0.012)"),
        (mm, wide(150.0), width(), fit(Fit::HoleH7), "150 H7", "150 H7"),
        (mm, wide(40.0), radial(face_ref("hole", &[])), TENTH, "R3 ±0.1", "R3 ±0.1"),
        (mm, wide(40.0), corner(), TENTH, "90° ±0.1°", "90° ±0.1°"),
        (mm, wide(40.0), corner(), limits(0.5, 0.0), "90° [+0.5°|0°]", "90° +0.5°/0°"),
        (inches, wide(50.8), width(), limits(0.127, -0.254), "2 [+0.005|−0.010]", "2 +0.005/−0.010"),
        (inches, wide(40.0), round(), fit(Fit::HoleH7), "⌀0.2362 H7 ( [+0.0005|0] )", "⌀0.2362 H7 (+0.0005/0)"),
    ] {
        let outcome = shown_in(units, ViewDirection::Top, &model, [0.0, -30.0], kind, tolerance);
        assert_eq!(printed(&outcome), [row]);
        assert_eq!(value_and_text(&outcome).1, text);
    }
}

#[test]
fn t_draw_22_at_a_callout_the_tolerance_belongs_to_the_diameter() {
    let blind = HoleDepth::Blind { depth: 10.0 };
    for (depth, tolerance, row, text) in [
        (blind, TENTH, "4× ⌀6.6 ±0.1 ↧10", "4× ⌀6.6 ±0.1 ↧10"),
        (blind, limits(0.1, 0.0), "4× ⌀6.6 [+0.1|0] ↧10", "4× ⌀6.6 +0.1/0 ↧10"),
        (blind, fit(Fit::HoleH7), "4× ⌀6.6 H7 ( [+0.015|0] ) ↧10", "4× ⌀6.6 H7 (+0.015/0) ↧10"),
        (HoleDepth::Through, limits(0.1, 0.0), "4× ⌀6.6 [+0.1|0]", "4× ⌀6.6 +0.1/0"),
    ] {
        let step = hole(6.6, depth, HoleStyle::Simple, None);
        let (model, kind) = (four_holes(&step), callout(&step));
        let outcome =
            shown_in(DisplayUnits::Millimeters, ViewDirection::Top, &model, [0.0, 30.0], kind.clone(), tolerance);
        assert_eq!((printed(&outcome), value_and_text(&outcome).1), (vec![row.to_owned()], text));
    }
    let step = hole(5.0, blind, HoleStyle::Simple, Some("M6x1"));
    let (model, kind) = (four_holes(&step), callout(&step));
    let outcome = shown_in(DisplayUnits::Millimeters, ViewDirection::Top, &model, [0.0, 30.0], kind, TENTH);
    let reason = "a threaded hole takes no tolerance here; write its class into the thread, such as M6x1-6H";
    assert_eq!(dangling(&outcome), reason);
}

#[test]
fn t_draw_22_a_broken_dimension_shows_no_tolerance_either() {
    let kind = sides("left", "gone");
    let outcome = shown_in(DisplayUnits::Millimeters, ViewDirection::Top, &wide(40.0), [0.0, -30.0], kind, TENTH);
    assert_eq!(dangling(&outcome), "the referenced shape no longer exists");
}

/// "40 ±0.1" is 7 characters of 2.8 wide. Beside "40", two small numbers of 4 characters take 8 and a gap of 0.8.
/// Around every text there is 1 of space.
#[test]
fn t_draw_22_the_dimension_line_leaves_room_for_the_tolerance() {
    let lines = |text_at, kind, tolerance| {
        let front = ViewDirection::Front;
        match shown_in(DisplayUnits::Millimeters, front, &wide(40.0), text_at, kind, tolerance) {
            DimensionOutcome::Value { lines, .. } => lines[2..].to_vec(),
            DimensionOutcome::Dangling { reason } => panic!("{reason}"),
        }
    };
    let assert_level = |tolerance, half: f64| {
        let [[from, left], [right, to]] = lines([0.0, -15.0], sides("left", "right"), tolerance)[..] else { panic!() };
        for (actual, expected) in [(from, -20.0), (left, -half), (right, half), (to, 20.0)] {
            assert_close(actual, [expected, -15.0], &format!("{tolerance:?}"));
        }
    };
    assert_level(TENTH, 10.8);
    assert_level(limits(0.2, -0.1), 8.2);
    assert_level(limits(0.0, -0.1), 8.2);
    assert_level(limits(0.1, 0.0), 8.2);
    // Two numbers with their gap are 6 high.
    let [[_, below], [above, _]] = lines([30.0, 0.0], sides("bottom", "top"), limits(0.2, -0.1))[..] else { panic!() };
    assert_close(below, [30.0, -4.0], "below the text");
    assert_close(above, [30.0, 4.0], "above the text");
}

/// The first hole lies at (-12, -2). Two rows are 5.6 + 3.5 high.
#[test]
fn t_draw_22_a_leader_begins_below_all_rows() {
    let head = HoleStyle::Counterbore { diameter: 11.0, depth: 6.4 };
    let step = hole(6.6, HoleDepth::Through, head, None);
    let outcome = dimension_in(ViewDirection::Top, &four_holes(&step), [-12.0, 30.0], callout(&step));
    let DimensionOutcome::Value { lines, .. } = &outcome else { panic!("{outcome:?}") };
    let [[from, to]] = lines[..] else { panic!("{lines:?}") };
    assert_close(from, [-12.0, 30.0 - 4.55 - 1.0], "below the second row");
    assert_close(to, [-12.0, 1.3], "on the rim");
}
