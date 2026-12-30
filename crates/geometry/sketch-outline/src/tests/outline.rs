use std::f64::consts::PI;

use allsmith_doc_model::EntityId;

use super::{Draw, Drawing, area, entities, round};
use crate::{Loop, SketchError, cut_lines, outline};

struct Expected {
    /// In the order of the loop, counter-clockwise.
    edge: Vec<EntityId>,
    cutouts: Vec<EntityId>,
    /// Of the edge and of each cut-out. Those run clockwise, so theirs is negative.
    areas: Vec<f64>,
}

/// 40 x 20 mm, neither in the order of the loop nor all in its direction.
fn rectangle(draw: &mut Drawing) -> Vec<EntityId> {
    let bottom = draw.line([0.0, 0.0], [40.0, 0.0]);
    let top = draw.line([0.0, 20.0], [40.0, 20.0]);
    let left = draw.line([0.0, 0.0], [0.0, 20.0]);
    let right = draw.line([40.0, 0.0], [40.0, 20.0]);
    vec![bottom, right, top, left]
}

/// The same with a radius of 5 mm at the corners.
fn rounded_rectangle(draw: &mut Drawing) -> Vec<EntityId> {
    vec![
        draw.line([5.0, 0.0], [35.0, 0.0]),
        draw.arc([35.0, 5.0], [35.0, 0.0], [40.0, 5.0]),
        draw.line([40.0, 5.0], [40.0, 15.0]),
        draw.arc([35.0, 15.0], [40.0, 15.0], [35.0, 20.0]),
        draw.line([35.0, 20.0], [5.0, 20.0]),
        draw.arc([5.0, 15.0], [5.0, 20.0], [0.0, 15.0]),
        draw.line([0.0, 15.0], [0.0, 5.0]),
        draw.arc([5.0, 5.0], [0.0, 5.0], [5.0, 0.0]),
    ]
}

#[test]
fn t_outline_01_the_outline_and_its_cutouts_are_found() {
    let cases: [(&str, Draw<Expected>); 4] = [
        ("rectangle", |draw| Expected { edge: rectangle(draw), cutouts: vec![], areas: vec![800.0] }),
        ("with arcs", |draw| Expected {
            edge: rounded_rectangle(draw),
            cutouts: vec![],
            areas: vec![800.0 - (4.0 - PI) * 25.0],
        }),
        ("circle", |draw| Expected {
            edge: vec![draw.circle([7.0, -3.0], 25.0)],
            cutouts: vec![],
            areas: vec![625.0 * PI],
        }),
        ("two holes", |draw| Expected {
            edge: rectangle(draw),
            cutouts: vec![draw.circle([10.0, 10.0], 3.0), draw.circle([30.0, 10.0], 2.0)],
            areas: vec![800.0, -9.0 * PI, -4.0 * PI],
        }),
    ];
    for (name, drawn) in cases {
        let mut draw = Drawing::default();
        let expected = drawn(&mut draw);
        let region = outline(&draw.done()).unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!(entities([&region.edge]), expected.edge, "{name}");
        assert_eq!(entities(&region.cutouts), expected.cutouts, "{name}");
        let areas: Vec<f64> = region.loops().map(area).collect();
        assert_eq!(areas, expected.areas.into_iter().map(round).collect::<Vec<_>>(), "{name}");
    }
}

#[test]
fn t_outline_01_curves_follow_each_other_around_the_board() {
    let mut draw = Drawing::default();
    rounded_rectangle(&mut draw);
    // A half disc as a cut-out, drawn counter-clockwise.
    draw.arc([20.0, 10.0], [24.0, 10.0], [16.0, 10.0]);
    draw.line([16.0, 10.0], [24.0, 10.0]);
    let region = outline(&draw.done()).unwrap();
    let ends = |line: &Loop| -> Vec<[[f64; 2]; 2]> { line.segments().map(|curve| [curve.start, curve.end]).collect() };
    assert_eq!(
        ends(&region.edge),
        [
            [[5.0, 0.0], [35.0, 0.0]],
            [[35.0, 0.0], [40.0, 5.0]],
            [[40.0, 5.0], [40.0, 15.0]],
            [[40.0, 15.0], [35.0, 20.0]],
            [[35.0, 20.0], [5.0, 20.0]],
            [[5.0, 20.0], [0.0, 15.0]],
            [[0.0, 15.0], [0.0, 5.0]],
            [[0.0, 5.0], [5.0, 0.0]],
        ]
    );
    assert_eq!(ends(&region.cutouts[0]), [[[24.0, 10.0], [16.0, 10.0]], [[16.0, 10.0], [24.0, 10.0]]]);
    let arc = region.cutouts[0].curves[1].segment;
    assert_eq!((arc.center, arc.radius, arc.clockwise), ([20.0, 10.0], 4.0, true));
}

#[test]
fn t_outline_02_anything_but_one_outline_is_refused_with_the_reason() {
    let cases: [(&str, Draw, SketchError, &str); 12] = [
        (
            "open by 0.01 mm",
            |draw| {
                draw.line([0.0, 0.0], [40.0, 0.0]);
                draw.line([40.0, 0.0], [40.0, 20.0]);
                draw.line([40.0, 20.0], [0.0, 20.0]);
                draw.line([0.0, 20.0], [0.0, 0.01]);
            },
            SketchError::OutlineOpen { at: [0.0, 0.0] },
            "the outline is open at (0.000, 0.000)",
        ),
        (
            "two side by side",
            |draw| {
                rectangle(draw);
                draw.polygon(&[[50.0, 0.0], [60.0, 0.0], [60.0, 10.0]]);
            },
            SketchError::SeveralOutlines { at: [50.0, 0.0] },
            "the sketch has more than one outline; another one is at (50.000, 0.000)",
        ),
        (
            "crossing itself",
            |draw| {
                draw.polygon(&[[0.0, 0.0], [10.0, 10.0], [10.0, 0.0], [0.0, 10.0]]);
            },
            SketchError::OutlineCrosses { at: [5.0, 5.0] },
            "the outline crosses or touches itself at (5.000, 5.000)",
        ),
        ("empty", |_| (), SketchError::NoOutline, "the sketch has no closed outline"),
        (
            "nothing but points and construction lines",
            |draw| {
                draw.point(3.0, 4.0);
                draw.line([0.0, 0.0], [5.0, 0.0]);
                draw.0.last_mut().unwrap().construction = true;
            },
            SketchError::NoOutline,
            "the sketch has no closed outline",
        ),
        (
            "an outline inside a cut-out",
            |draw| {
                rectangle(draw);
                draw.circle([20.0, 10.0], 8.0);
                draw.circle([20.0, 10.0], 3.0);
            },
            SketchError::SeveralOutlines { at: [23.0, 10.0] },
            "the sketch has more than one outline; another one is at (23.000, 10.000)",
        ),
        (
            "a cut-out that crosses the edge",
            |draw| {
                rectangle(draw);
                draw.polygon(&[[30.0, 5.0], [50.0, 5.0], [30.0, 15.0]]);
            },
            SketchError::OutlineCrosses { at: [40.0, 5.0] },
            "the outline crosses or touches itself at (40.000, 5.000)",
        ),
        (
            "a cut-out that touches the edge",
            |draw| {
                rectangle(draw);
                draw.circle([20.0, 5.0], 5.0);
            },
            SketchError::OutlineCrosses { at: [20.0, 0.0] },
            "the outline crosses or touches itself at (20.000, 0.000)",
        ),
        (
            "two cut-outs that touch",
            |draw| {
                rectangle(draw);
                draw.circle([10.0, 10.0], 5.0);
                draw.circle([20.0, 10.0], 5.0);
            },
            SketchError::OutlineCrosses { at: [15.0, 10.0] },
            "the outline crosses or touches itself at (15.000, 10.000)",
        ),
        (
            "a line that leads off",
            |draw| {
                draw.polygon(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]]);
                draw.line([10.0, 0.0], [20.0, 0.0]);
            },
            SketchError::OutlineBranch { at: [10.0, 0.0] },
            "more than two curves meet at (10.000, 0.000); an outline needs simple closed loops",
        ),
        (
            "a corner on the opposite side",
            |draw| {
                draw.polygon(&[[0.0, 0.0], [10.0, 0.0], [10.0, 5.0], [6.0, 0.0], [0.0, 5.0]]);
            },
            SketchError::OutlineCrosses { at: [6.0, 0.0] },
            "the outline crosses or touches itself at (6.000, 0.000)",
        ),
        (
            "an arc with ends at different distances",
            |draw| {
                draw.arc([0.0, 0.0], [5.0, 0.0], [-5.1, 0.0]);
                draw.line([-5.1, 0.0], [5.0, 0.0]);
            },
            SketchError::UnevenArc,
            "the ends of an arc are not at the same distance from its centre",
        ),
    ];
    for (name, draw_case, reason, text) in cases {
        let mut draw = Drawing::default();
        draw_case(&mut draw);
        let refused = outline(&draw.done()).expect_err(name);
        assert_eq!(rounded(&refused), rounded(&reason), "{name}");
        assert_eq!(refused.to_string(), text, "{name}");
    }
}

#[test]
fn t_session_120_lines_to_cut_lie_beside_or_within_each_other_but_never_touch() {
    let mut draw = Drawing::default();
    let mut drawn = rectangle(&mut draw);
    let circles = [([20.0, 10.0], 8.0), ([20.0, 10.0], 3.0), ([60.0, 10.0], 5.0)];
    drawn.extend(circles.map(|(center, radius)| draw.circle(center, radius)));
    let lines = cut_lines(&draw.done()).unwrap();
    assert_eq!((lines.len(), entities(&lines)), (4, drawn));

    let mut draw = Drawing::default();
    rectangle(&mut draw);
    draw.circle([20.0, 5.0], 5.0);
    let refused = cut_lines(&draw.done()).unwrap_err();
    assert_eq!(rounded(&refused), SketchError::OutlineCrosses { at: [20.0, 0.0] });
}

/// Without the last digits of a place that was calculated.
fn rounded(error: &SketchError) -> SketchError {
    match error {
        SketchError::OutlineCrosses { at } => SketchError::OutlineCrosses { at: at.map(round) },
        other => other.clone(),
    }
}
