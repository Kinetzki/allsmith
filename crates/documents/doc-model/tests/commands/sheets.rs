//! Which lines a view shows, hole callouts, tolerances and fits.

use allsmith_doc_model::{
    Command, Dimension, DimensionKind, DimensionTarget, DimensionTolerance, DocError, DrawingView, Fit, InstanceId,
    Project, TitleBlock, ViewId, ViewLines, apply,
    files::{from_files, to_files},
};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::common::*;

fn front() -> ViewId {
    ViewId(Uuid::from_u128(0x3101))
}

fn on(shape: allsmith_doc_model::ShapeRef) -> DimensionTarget {
    DimensionTarget { instance: None, shape }
}

fn length() -> DimensionKind {
    DimensionKind::Linear { a: on(edge(EXTRUDE)), b: None }
}

fn angle() -> DimensionKind {
    DimensionKind::Angle { a: on(edge(EXTRUDE)), b: on(face(EXTRUDE)) }
}

fn hole() -> DimensionKind {
    DimensionKind::Hole { edge: on(edge(EXTRUDE)) }
}

fn add(kind: DimensionKind, tolerance: Option<DimensionTolerance>) -> Result<Project, DocError> {
    let dimension = Dimension { tolerance, ..Dimension::new(front(), kind, [0.0, 0.0]) };
    apply(&full_project(), &Command::AddDimension { drawing: DRAWING, dimension })
}

fn the_drawing(project: &Project) -> Value {
    serde_json::from_str(&to_files(project)[&format!("drawings/{DRAWING}.json")]).unwrap()
}

/// In micrometres, as tables for workshops print them, from ISO 286-1.
#[test]
fn t_doc_53_a_fit_has_the_deviations_of_the_standard() {
    const UP_TO: [f64; 10] = [3.0, 6.0, 10.0, 18.0, 30.0, 50.0, 65.0, 80.0, 100.0, 120.0];
    let above_zero = |uppers: [i32; 10]| uppers.map(|upper| [upper, 0]);
    let below_zero = |lowers: [i32; 10]| lowers.map(|lower| [0, lower]);
    let pairs = |uppers: [i32; 10], lowers: [i32; 10]| std::array::from_fn(|at| [uppers[at], lowers[at]]);
    let table: [(Fit, [[i32; 2]; 10]); 9] = [
        (Fit::HoleH7, above_zero([10, 12, 15, 18, 21, 25, 30, 30, 35, 35])),
        (Fit::HoleH8, above_zero([14, 18, 22, 27, 33, 39, 46, 46, 54, 54])),
        (
            Fit::ShaftF7,
            pairs(
                [-6, -10, -13, -16, -20, -25, -30, -30, -36, -36],
                [-16, -22, -28, -34, -41, -50, -60, -60, -71, -71],
            ),
        ),
        (
            Fit::ShaftG6,
            pairs([-2, -4, -5, -6, -7, -9, -10, -10, -12, -12], [-8, -12, -14, -17, -20, -25, -29, -29, -34, -34]),
        ),
        (Fit::ShaftH6, below_zero([-6, -8, -9, -11, -13, -16, -19, -19, -22, -22])),
        (Fit::ShaftK6, pairs([6, 9, 10, 12, 15, 18, 21, 21, 25, 25], [0, 1, 1, 1, 2, 2, 2, 2, 3, 3])),
        (Fit::ShaftN6, pairs([10, 16, 19, 23, 28, 33, 39, 39, 45, 45], [4, 8, 10, 12, 15, 17, 20, 20, 23, 23])),
        (Fit::ShaftP6, pairs([12, 20, 24, 29, 35, 42, 51, 51, 59, 59], [6, 12, 15, 18, 22, 26, 32, 32, 37, 37])),
        (Fit::ShaftS6, pairs([20, 27, 32, 39, 48, 59, 72, 78, 93, 101], [14, 19, 23, 28, 35, 43, 53, 59, 71, 79])),
    ];
    assert_eq!(table.map(|(fit, _)| fit), Fit::ALL);
    for (fit, limits) in table {
        let mut above = 0.0;
        for (up_to, limits) in UP_TO.into_iter().zip(limits) {
            let millimetres = Some(limits.map(|limit| f64::from(limit) / 1000.0));
            for size in [above + 0.001, up_to, up_to + 1e-10] {
                assert_eq!(fit.deviations(size), millimetres, "{} at {size}", fit.code());
            }
            above = up_to;
        }
        assert_eq!(fit.deviations(120.001), None, "{}", fit.code());
        assert_eq!(serde_json::to_value(fit).unwrap(), fit.code());
    }
}

#[test]
fn t_doc_53_tolerances_that_make_sense_are_kept_with_the_dimension() {
    let both = |value| DimensionTolerance::Both { value };
    let limits = |upper, lower| DimensionTolerance::Limits { upper, lower };
    let fit = |code| DimensionTolerance::Fit { code };
    let round = || DimensionKind::Diameter { edge: on(face(EXTRUDE)) };
    for (kind, tolerance, written) in [
        (length(), both(0.1), json!({ "type": "both", "value": 0.1 })),
        (length(), limits(0.2, -0.1), json!({ "type": "limits", "upper": 0.2, "lower": -0.1 })),
        (length(), limits(0.3, 0.1), json!({ "type": "limits", "upper": 0.3, "lower": 0.1 })),
        (length(), limits(-1.0, -1.001), json!({ "type": "limits", "upper": -1.0, "lower": -1.001 })),
        (length(), fit(Fit::ShaftG6), json!({ "type": "fit", "code": "g6" })),
        (round(), fit(Fit::HoleH7), json!({ "type": "fit", "code": "H7" })),
        (hole(), fit(Fit::HoleH8), json!({ "type": "fit", "code": "H8" })),
        (hole(), both(0.05), json!({ "type": "both", "value": 0.05 })),
        (angle(), both(0.5), json!({ "type": "both", "value": 0.5 })),
        (DimensionKind::Radial { edge: on(edge(EXTRUDE)) }, both(0.001), json!({ "type": "both", "value": 0.001 })),
    ] {
        let project = add(kind, Some(tolerance)).unwrap();
        let drawing = the_drawing(&project);
        assert_eq!(drawing["dimensions"].as_array().unwrap().last().unwrap()["tolerance"], written);
        assert_eq!(from_files(&to_files(&project)).unwrap(), project);
    }
}

#[test]
fn t_doc_53_tolerances_that_make_no_sense_are_refused_with_the_field() {
    let both = |value| DimensionTolerance::Both { value };
    let limits = |upper, lower| DimensionTolerance::Limits { upper, lower };
    let fit = DimensionTolerance::Fit { code: Fit::HoleH7 };
    for (kind, tolerance, field) in [
        (length(), both(0.0), "value"),
        (length(), both(-0.1), "value"),
        (length(), both(0.0009), "value"),
        (length(), both(f64::NAN), "value"),
        (length(), both(2e6), "value"),
        (angle(), both(361.0), "value"),
        (length(), limits(-0.2, 0.1), "upper"),
        (length(), limits(0.1, 0.1), "upper"),
        (length(), limits(f64::INFINITY, 0.0), "upper"),
        (length(), limits(0.0, f64::NEG_INFINITY), "lower"),
        (angle(), fit, "code"),
        (DimensionKind::Radial { edge: on(edge(EXTRUDE)) }, fit, "code"),
    ] {
        let refused = add(kind.clone(), Some(tolerance)).unwrap_err();
        let expected = format!("dimension.tolerance.{field}");
        assert!(
            matches!(&refused, DocError::InvalidArgs { field, .. } if *field == expected),
            "{tolerance:?} of {kind:?}: {refused:?}"
        );
    }
    let unknown = serde_json::from_value::<DimensionTolerance>(json!({ "type": "fit", "code": "H9" }));
    let reason = unknown.unwrap_err().to_string();
    assert!(Fit::ALL.iter().all(|fit| reason.contains(fit.code())), "{reason}");
}

#[test]
fn t_doc_53_a_callout_needs_a_shape_of_the_view_like_any_other_dimension() {
    for shape in [edge(EXTRUDE), face(EXTRUDE)] {
        add(DimensionKind::Hole { edge: on(shape) }, None).unwrap();
    }
    let instance = Some(InstanceId(Uuid::from_u128(0x2102)));
    let elsewhere = DimensionKind::Hole { edge: DimensionTarget { instance, shape: edge(EXTRUDE) } };
    let refused = add(elsewhere, None).unwrap_err();
    assert!(
        matches!(&refused, DocError::InvalidArgs { field, .. } if field == "dimension.kind.edge.instance"),
        "{refused:?}"
    );
}

#[test]
fn t_doc_53_the_lines_of_a_view_are_kept_and_stay_out_of_the_file_when_they_are_the_usual_ones() {
    let project = full_project();
    let view = &project.drawings[0].views[0];
    assert_eq!(view.lines, ViewLines { hidden: true, smooth: false });
    for (lines, written) in [
        (ViewLines { hidden: false, smooth: false }, Some(json!({ "hidden": false, "smooth": false }))),
        (ViewLines { hidden: true, smooth: true }, Some(json!({ "hidden": true, "smooth": true }))),
        (ViewLines::USUAL, None),
    ] {
        let edited = Command::EditView { drawing: DRAWING, view: DrawingView { lines, ..view.clone() } };
        let edited = apply(&project, &edited).unwrap();
        assert_eq!(edited.drawings[0].views[0].lines, lines);
        assert_eq!(the_drawing(&edited)["views"][0].get("lines"), written.as_ref());
        assert_eq!(from_files(&to_files(&edited)).unwrap(), edited);
    }
    let only_one: ViewLines = serde_json::from_value(json!({ "smooth": true })).unwrap();
    assert_eq!(only_one, ViewLines { hidden: true, smooth: true });
}

#[test]
fn t_doc_53_the_general_tolerance_stays_out_of_the_file_while_it_is_empty() {
    let set = |tolerances: &str| {
        let title_block = TitleBlock { tolerances: tolerances.into(), ..TitleBlock::default() };
        let edited = apply(&full_project(), &Command::SetTitleBlock { drawing: DRAWING, title_block })?;
        assert_eq!(from_files(&to_files(&edited)).unwrap(), edited);
        Ok::<Value, DocError>(the_drawing(&edited)["title_block"]["tolerances"].clone())
    };
    assert_eq!(set("ISO 2768-m").unwrap(), "ISO 2768-m");
    assert_eq!(set("").unwrap(), Value::Null);
    let too_long = set(&"x".repeat(100_000)).unwrap_err();
    assert!(
        matches!(&too_long, DocError::InvalidArgs { field, .. } if field == "title_block.tolerances"),
        "{too_long:?}"
    );
}
