//! Section views: what is asked of the kernel, and how the cut is hatched.

use crate::support::*;
use allsmith_doc_model::{DisplayUnits, Point2, ViewDirection};
use allsmith_drawing_engine::render;
use allsmith_sheet_model::{RenderedView, ViewOutcome};

/// The block cut along the hole's axis, seen from the front: 40 wide, 10 high, with the hole
/// between x = 27 and 33.
fn cut_through_hole() -> Vec<Vec<Vec<[f64; 3]>>> {
    let rectangle =
        |from: f64, to: f64| vec![vec![[from, 5.0, 0.0], [to, 5.0, 0.0], [to, 5.0, 10.0], [from, 5.0, 10.0]]];
    vec![rectangle(0.0, 27.0), rectangle(33.0, 40.0)]
}

fn drawn(view: &RenderedView) -> (&Vec<Vec<Vec<Point2>>>, &Vec<[Point2; 2]>) {
    match &view.outcome {
        ViewOutcome::Drawn { cut_faces, hatch, .. } => (cut_faces, hatch),
        ViewOutcome::Failed { reason } => panic!("failed: {reason}"),
    }
}

#[test]
fn t_draw_02_a_section_cuts_the_parents_model_and_looks_against_the_normal() {
    let model = Model::part(block([40.0, 20.0, 10.0], 3.0));
    let mut kernel = FakeKernel::of(&model);
    kernel.cut_faces = cut_through_hole();
    let drawing = drawing(
        vec![
            view(1, [100.0, 200.0], base(ViewDirection::Top)),
            view(2, [100.0, 100.0], section(1, [0.0, 5.0, 0.0], [0.0, -2.0, 0.0])),
        ],
        vec![],
    );
    let sheet = render(&drawing, DisplayUnits::Millimeters, &model, &kernel).unwrap();

    let request = kernel.views()[1];
    assert_eq!(request.toward_viewer, [0.0, -1.0, 0.0]);
    assert_eq!(request.up, [0.0, 0.0, 1.0], "unfolded downwards from the top view");
    let plane = request.section.expect("a section plane");
    assert_eq!((plane.origin, plane.normal), ([0.0, 5.0, 0.0], [0.0, -1.0, 0.0]));

    let (cut_faces, hatch) = drawn(&sheet.views[1]);
    let left = &cut_faces[0][0];
    let expected = [[80.0, 95.0], [107.0, 95.0], [107.0, 105.0], [80.0, 105.0], [80.0, 95.0]];
    assert_eq!(left.len(), expected.len(), "the outline is closed");
    for (actual, expected) in left.iter().zip(expected) {
        assert_close(*actual, expected, "cut outline");
    }

    assert!(hatch.len() > 10, "{} hatch lines", hatch.len());
    for [from, to] in hatch {
        assert!(((to[1] - from[1]) - (to[0] - from[0])).abs() < 1e-9, "45 degrees: {from:?} {to:?}");
        for [x, y] in [from, to] {
            let in_a_cut = (80.0 - 1e-9..=107.0 + 1e-9).contains(x) || (113.0 - 1e-9..=120.0 + 1e-9).contains(x);
            assert!(in_a_cut && (95.0 - 1e-9..=105.0 + 1e-9).contains(y), "({x}, {y}) is outside the cut");
        }
        assert!((from[0] < 110.0) == (to[0] < 110.0), "no hatch line crosses the hole");
    }
}

#[test]
fn t_draw_02_holes_in_a_cut_face_are_not_hatched() {
    let model = Model::part(block([40.0, 20.0, 10.0], 3.0));
    let mut kernel = FakeKernel::of(&model);
    let square = |low: f64, high: f64| vec![[low, 5.0, low], [high, 5.0, low], [high, 5.0, high], [low, 5.0, high]];
    kernel.cut_faces = vec![vec![square(0.0, 40.0), square(10.0, 30.0)]];
    kernel.answer = Box::new(|_| None);
    let drawing = drawing(
        vec![
            view(1, [0.0, 0.0], base(ViewDirection::Front)),
            view(2, [0.0, 0.0], section(1, [0.0, 5.0, 0.0], [0.0, -1.0, 0.0])),
        ],
        vec![],
    );
    let sheet = render(&drawing, DisplayUnits::Millimeters, &model, &kernel).unwrap();
    let (cut_faces, hatch) = drawn(&sheet.views[1]);
    let outer_corner = cut_faces[0][0][0];
    let area_hatched: f64 = hatch.iter().map(|[a, b]| (b[0] - a[0]).hypot(b[1] - a[1])).sum();
    for [from, to] in hatch {
        let middle = [(from[0] + to[0]) / 2.0 - outer_corner[0], (from[1] + to[1]) / 2.0 - outer_corner[1]];
        let in_hole = middle.iter().all(|value| (10.0 + 1e-9..30.0 - 1e-9).contains(value));
        assert!(!in_hole, "{middle:?} is in the hole");
    }
    // Lines 3 mm apart over 40 x 40 less 20 x 20 have a total length close to 1200 / 3.
    assert!((area_hatched - 400.0).abs() < 25.0, "{area_hatched}");
}

#[test]
fn t_draw_02_a_plane_that_misses_the_body_fails_that_view() {
    let drawing = drawing(
        vec![
            view(1, [0.0, 0.0], base(ViewDirection::Front)),
            view(2, [0.0, 100.0], section(1, [0.0, 500.0, 0.0], [0.0, -1.0, 0.0])),
        ],
        vec![],
    );
    let (sheet, _) = render_with(&drawing, &Model::part(block([40.0, 20.0, 10.0], 3.0)));
    assert_eq!(failure(&sheet.views[1]), "the section plane does not cut the model");
    visible(&sheet.views[0]);
}

#[test]
fn t_draw_02_a_plane_without_direction_fails_that_view() {
    for (origin, normal) in
        [([0.0; 3], [0.0; 3]), ([0.0; 3], [f64::NAN, 0.0, 1.0]), ([f64::INFINITY, 0.0, 0.0], [0.0, 0.0, 1.0])]
    {
        let drawing = drawing(
            vec![view(1, [0.0, 0.0], base(ViewDirection::Front)), view(2, [0.0, 0.0], section(1, origin, normal))],
            vec![],
        );
        let (sheet, kernel) = render_with(&drawing, &Model::part(block([40.0, 20.0, 10.0], 3.0)));
        assert!(failure(&sheet.views[1]).starts_with("the section plane has no valid"));
        assert_eq!(kernel.views().len(), 1, "nothing is asked for an impossible plane");
    }
}
