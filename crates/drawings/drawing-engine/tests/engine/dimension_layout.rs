//! Where the lines and arrows of a dimension go. Views are centred on the origin at 1:1, so
//! the 40 x 20 x 10 block spans ±20 by ±5 from the front and ±20 by ±10 from the top.

use allsmith_doc_model::{Point2, ViewDirection};
use allsmith_sheet_model::DimensionOutcome;

use crate::support::*;

type Segments = Vec<[Point2; 2]>;

fn layout(
    direction: ViewDirection,
    model: &Model,
    text_at: Point2,
    kind: allsmith_doc_model::DimensionKind,
) -> [Segments; 2] {
    match dimension_in(direction, model, text_at, kind) {
        DimensionOutcome::Value { lines, arrows, .. } => [lines, arrows],
        DimensionOutcome::Dangling { reason } => panic!("dangling: {reason}"),
    }
}

fn assert_segments(actual: &Segments, expected: &[[Point2; 2]], what: &str) {
    assert_eq!(actual.len(), expected.len(), "{what}: {actual:?}");
    for (actual, expected) in actual.iter().zip(expected) {
        assert_close(actual[0], expected[0], what);
        assert_close(actual[1], expected[1], what);
    }
}

fn plate() -> Model {
    Model::part(block([40.0, 20.0, 10.0], 3.0))
}

fn faces(a: &str, b: &str) -> allsmith_doc_model::DimensionKind {
    distance(face_ref(a, &[]), face_ref(b, &[]))
}

fn polar(middle: Point2, radius: f64, degrees: f64) -> Point2 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    [middle[0] + radius * cos, middle[1] + radius * sin]
}

/// "40" is 5.6 wide and gets 1 of space at each side.
#[test]
fn t_draw_03_a_wide_distance_has_its_arrows_inside_and_a_gap_for_the_text() {
    let [lines, arrows] = layout(ViewDirection::Front, &plate(), [0.0, -15.0], faces("left", "right"));
    let expected = [
        [[-20.0, -6.0], [-20.0, -17.0]],
        [[20.0, -6.0], [20.0, -17.0]],
        [[-20.0, -15.0], [-3.8, -15.0]],
        [[3.8, -15.0], [20.0, -15.0]],
    ];
    assert_segments(&lines, &expected, "lines");
    assert_segments(&arrows, &[[[-20.0, -15.0], [-1.0, 0.0]], [[20.0, -15.0], [1.0, 0.0]]], "arrows");
}

/// "10" is 3.5 high, so 2.25 are left at each side of it: too little for an arrow of 3.
#[test]
fn t_draw_03_a_narrow_distance_has_its_arrows_outside() {
    let [lines, arrows] = layout(ViewDirection::Front, &plate(), [30.0, 0.0], faces("bottom", "top"));
    let expected = [
        [[21.0, -5.0], [32.0, -5.0]],
        [[21.0, 5.0], [32.0, 5.0]],
        [[30.0, -11.0], [30.0, -2.75]],
        [[30.0, 2.75], [30.0, 11.0]],
    ];
    assert_segments(&lines, &expected, "lines");
    assert_segments(&arrows, &[[[30.0, -5.0], [0.0, 1.0]], [[30.0, 5.0], [0.0, -1.0]]], "arrows");
}

#[test]
fn t_draw_03_a_text_beside_the_shapes_gets_the_line_extended_to_it() {
    let [lines, arrows] = layout(ViewDirection::Front, &plate(), [35.0, -15.0], faces("left", "right"));
    assert_segments(&lines[2..].to_vec(), &[[[-20.0, -15.0], [31.2, -15.0]]], "dimension line");
    assert_segments(&arrows, &[[[-20.0, -15.0], [-1.0, 0.0]], [[20.0, -15.0], [1.0, 0.0]]], "arrows");
}

/// A text wider than the distance would cover the extension lines, so the dimension line moves
/// out from under it, towards the part.
#[test]
fn t_draw_03_a_text_that_does_not_fit_sits_beyond_the_dimension_line() {
    let thin = Model::part(block([40.0, 20.0, 4.0], 3.0));
    let [lines, arrows] = layout(ViewDirection::Front, &thin, [30.0, 0.0], faces("bottom", "top"));
    let expected = [[[21.0, -2.0], [27.6, -2.0]], [[21.0, 2.0], [27.6, 2.0]], [[25.6, -8.0], [25.6, 8.0]]];
    assert_segments(&lines, &expected, "lines");
    assert_segments(&arrows, &[[[25.6, -2.0], [0.0, 1.0]], [[25.6, 2.0], [0.0, -1.0]]], "arrows");
}

#[test]
fn t_draw_03_a_dimension_line_across_the_shape_needs_no_extension_lines() {
    let [lines, _] = layout(ViewDirection::Top, &plate(), [0.0, 2.0], faces("left", "right"));
    assert_segments(&lines, &[[[-20.0, 2.0], [-3.8, 2.0]], [[3.8, 2.0], [20.0, 2.0]]], "lines");
}

/// The line from the text stops at the circle, on the way to its centre at (10, -5).
#[test]
fn t_draw_03_a_hole_seen_round_gets_a_leader_towards_its_centre() {
    let diagonal = std::f64::consts::FRAC_1_SQRT_2;
    let tip = [10.0 + 3.0 * diagonal, -5.0 + 3.0 * diagonal];
    for kind in [diameter(face_ref("hole", &[])), radial(edge_ref("hole|top", &["hole", "top"]))] {
        let [lines, arrows] = layout(ViewDirection::Top, &plate(), [25.0, 10.0], kind);
        assert_segments(&lines, &[[[22.25, 7.25], tip]], "leader");
        assert_segments(&arrows, &[[tip, [-diagonal, -diagonal]]], "arrow");
    }
}

/// The hole runs vertically here, between x = 7 and 13.
#[test]
fn t_draw_03_a_hole_seen_from_the_side_is_dimensioned_across() {
    let [lines, arrows] = layout(ViewDirection::Front, &plate(), [30.0, -15.0], diameter(face_ref("hole", &[])));
    let expected = [[[13.0, -6.0], [13.0, -17.0]], [[7.0, -6.0], [7.0, -17.0]], [[26.2, -15.0], [1.0, -15.0]]];
    assert_segments(&lines, &expected, "lines");
    assert_segments(&arrows, &[[[13.0, -15.0], [-1.0, 0.0]], [[7.0, -15.0], [1.0, 0.0]]], "arrows");
}

#[test]
fn t_draw_03_a_text_inside_a_large_circle_breaks_a_line_across_it() {
    let disc = Model::part(topology(vec![], vec![arc([0.0; 3], 30.0, [0.0, 360.0], ["rim", "top"])]));
    let rim = || edge_ref("rim|top", &["rim", "top"]);
    let [lines, arrows] = layout(ViewDirection::Top, &disc, [10.0, 0.0], diameter(rim()));
    // "⌀60" is 8.4 wide.
    assert_segments(&lines, &[[[-30.0, 0.0], [4.8, 0.0]], [[15.2, 0.0], [30.0, 0.0]]], "diameter");
    assert_segments(&arrows, &[[[-30.0, 0.0], [-1.0, 0.0]], [[30.0, 0.0], [1.0, 0.0]]], "diameter arrows");

    let [lines, arrows] = layout(ViewDirection::Top, &disc, [10.0, 0.0], radial(rim()));
    assert_segments(&lines, &[[[0.0, 0.0], [4.8, 0.0]], [[15.2, 0.0], [30.0, 0.0]]], "radius");
    assert_segments(&arrows, &[[[30.0, 0.0], [1.0, 0.0]]], "radius arrow");
}

/// A quarter arc of radius 5 from +X to +Y. Its bounds put the arc's centre at (-2.5, -2.5).
#[test]
fn t_draw_03_leaders_of_an_arc_end_on_the_arc() {
    let diagonal = std::f64::consts::FRAC_1_SQRT_2;
    let on_arc = [-2.5 + 5.0 * diagonal; 2];
    for (is_reversed, text_at, tip, direction) in [
        (false, [10.0, 10.0], on_arc, [-diagonal, -diagonal]),
        (true, [10.0, 10.0], on_arc, [-diagonal, -diagonal]),
        (false, [-12.5, -12.5], on_arc, [diagonal, diagonal]),
        (false, [-12.5, 12.5], [-2.5, 2.5], [0.0, -1.0]),
        (true, [-12.5, 12.5], [-2.5, 2.5], [0.0, -1.0]),
        (false, [12.5, -12.5], [2.5, -2.5], [-1.0, 0.0]),
    ] {
        let mut fillet = arc([0.0; 3], 5.0, [0.0, 90.0], ["fillet", "top"]);
        if is_reversed {
            std::mem::swap(&mut fillet.start, &mut fillet.end);
        }
        let model = Model::part(topology(vec![], vec![fillet]));
        let reference = edge_ref("fillet|top", &["fillet", "top"]);
        let [_, arrows] = layout(ViewDirection::Top, &model, text_at, radial(reference));
        assert_segments(&arrows, &[[tip, direction]], &format!("text at {text_at:?}, reversed: {is_reversed}"));
    }
}

/// The 30° ramp starts at the lower left corner; the text sits 50 away from it, halfway up.
#[test]
fn t_draw_03_an_angle_gets_an_arc_around_the_corner() {
    let height = 40.0 * 30f64.to_radians().tan();
    let apex = [-20.0, -height / 2.0];
    let at = |radius, degrees| polar(apex, radius, degrees);
    let model = Model::part(wedge(30.0));
    let kind = angle(face_ref("bottom", &[]), face_ref("ramp", &[]));
    let [lines, arrows] = layout(ViewDirection::Front, &model, at(50.0, 15.0), kind);

    let ramp_length = 40.0 / 30f64.to_radians().cos();
    assert_segments(
        &lines[..2].to_vec(),
        &[[at(41.0, 0.0), at(52.0, 0.0)], [at(ramp_length + 1.0, 30.0), at(52.0, 30.0)]],
        "extension lines",
    );
    assert_close(lines[2][0], at(50.0, 0.0), "arc start");
    assert_close(lines[lines.len() - 1][1], at(50.0, 30.0), "arc end");
    for point in lines[2..].iter().flatten() {
        let radius = (point[0] - apex[0]).hypot(point[1] - apex[1]);
        assert!((radius - 50.0).abs() < 1e-9, "{point:?} is on the arc");
        let off_text = (point[0] - at(50.0, 15.0)[0]).hypot(point[1] - at(50.0, 15.0)[1]);
        assert!(off_text > 2.5, "{point:?} runs into the text");
    }
    assert_close(arrows[0][0], at(50.0, 0.0), "first arrow");
    assert_close(arrows[1][0], at(50.0, 30.0), "second arrow");
    assert!(arrows[0][1][1] < -0.99 && arrows[1][1][1] > 0.8, "arrows point away from each other: {arrows:?}");
}

/// The bottom reaches 10 from the corner and the right side 14.14. The text sits 15 from it. Other
/// edges that only touch the bottom end 20 from the corner.
#[test]
fn t_draw_03_an_angle_beyond_its_faces_gets_a_helper_line_to_each() {
    let at = |radius, degrees| polar([5.0, -5.0], radius, degrees);
    let kind = angle(face_ref("bottom", &[]), face_ref("right", &[]));
    let [lines, _] = layout(ViewDirection::Front, &Model::part(trough()), at(15.0, 112.5), kind);
    let expected = [[at(11.0, 180.0), at(17.0, 180.0)], [at(15.0, 45.0), at(17.0, 45.0)]];
    assert_segments(&lines[..2].to_vec(), &expected, "helper lines");
}

#[test]
fn t_draw_03_faces_seen_from_straight_ahead_get_a_plain_leader() {
    let [lines, arrows] = layout(ViewDirection::Top, &plate(), [0.0, -30.0], faces("bottom", "top"));
    assert_segments(&lines, &[[[0.0, -27.25], [0.0, 0.0]]], "leader");
    assert_segments(&arrows, &[[[0.0, 0.0], [0.0, 1.0]]], "arrow");
}
