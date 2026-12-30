//! What stands at holes. Their faces have the names that the worker gives them.

use allsmith_doc_model::{DimensionKind, Feature, FeatureId, FeatureKind, HoleDepth, HoleStyle, ViewDirection};
use allsmith_kernel_proto::{CurveKind, SurfaceKind};
use allsmith_sheet_model::DimensionOutcome;

use crate::support::*;

const BLIND: HoleDepth = HoleDepth::Blind { depth: 10.0 };
const COUNTERBORE: HoleStyle = HoleStyle::Counterbore { diameter: 11.0, depth: 6.4 };
const COUNTERSINK: HoleStyle = HoleStyle::Countersink { diameter: 12.6, angle: 90.0 };

pub fn hole(diameter: f64, depth: HoleDepth, style: HoleStyle, thread: Option<&str>) -> Feature {
    let thread = thread.map(str::to_owned);
    Feature::new(FeatureKind::Hole { sketch: FeatureId::new(), diameter, depth, style, thread, target: None })
}

/// One hole of a step: the copies that led to it, the point of the sketch, where it is and how much larger it became.
struct Place {
    copies: &'static str,
    point: u32,
    at: [f64; 2],
    scale: f64,
}

const fn place(copies: &'static str, point: u32, at: [f64; 2]) -> Place {
    Place { copies, point, at, scale: 1.0 }
}

const FOUR: [Place; 4] =
    [place("", 1, [8.0, 8.0]), place("", 2, [32.0, 8.0]), place("", 3, [8.0, 12.0]), place("", 4, [32.0, 12.0])];

/// The plate of 40 x 20 x 10 with the walls and rims of the holes that `step` drilled from its top.
fn plate(step: &Feature, places: &[Place]) -> Model {
    let FeatureKind::Hole { diameter, style, .. } = step.kind else { panic!("{step:?}") };
    let mut topology = block([40.0, 20.0, 10.0], 3.0);
    let body = &mut topology.bodies[0];
    for Place { copies, point, at: [x, y], scale } in places {
        let name = |role: &str| format!("{copies}{}/{role}/{point}", step.id);
        let radius = diameter / 2.0 * scale;
        let mut circle = |z: f64, radius: f64, a: &str, b: &str| {
            body.edges.push(arc([*x, *y, z], radius, [0.0, 360.0], [a, b]));
        };
        circle(0.0, radius, "bottom", &name("side"));
        let up = [0.0, 0.0, 1.0];
        match style {
            HoleStyle::Simple => circle(10.0, radius, "top", &name("side")),
            HoleStyle::Counterbore { diameter, .. } => {
                circle(10.0, diameter / 2.0 * scale, "top", &name("counterbore"));
                circle(4.0, radius, &name("counterbore_floor"), &name("side"));
                body.faces.push(cylinder(&name("counterbore"), [*x, *y, 7.0], up, diameter / 2.0 * scale));
                body.faces.push(plane(&name("counterbore_floor"), [*x, *y, 4.0], up));
            }
            HoleStyle::Countersink { diameter, .. } => {
                circle(10.0, diameter / 2.0 * scale, "top", &name("countersink"));
                circle(7.0, radius, &name("countersink"), &name("side"));
                body.faces.push(shape_face(&name("countersink"), SurfaceKind::Cone, [*x, *y, 8.5], up, Some(5.0)));
            }
        }
        body.faces.push(cylinder(&name("side"), [*x, *y, 5.0], up, radius));
    }
    Model { features: vec![step.clone()], ..Model::part(topology) }
}

pub fn four_holes(step: &Feature) -> Model {
    plate(step, &FOUR)
}

/// A callout at the rim that the first hole has in the bottom of the plate.
pub fn callout(step: &Feature) -> DimensionKind {
    at_edge("bottom", &format!("{}/side/1", step.id))
}

fn at_edge(a: &str, b: &str) -> DimensionKind {
    let name = allsmith_shape_refs::names::edge_name(a, b);
    DimensionKind::Hole { edge: target(edge_ref(&name, &[a, b])) }
}

fn at_face(name: &str) -> DimensionKind {
    DimensionKind::Hole { edge: target(face_ref(name, &[])) }
}

fn from_top(model: &Model, kind: DimensionKind) -> DimensionOutcome {
    dimension_in(ViewDirection::Top, model, [0.0, 30.0], kind)
}

fn arrows(outcome: &DimensionOutcome) -> &[[[f64; 2]; 2]] {
    let DimensionOutcome::Value { arrows, .. } = outcome else { panic!("{outcome:?}") };
    arrows
}

#[test]
fn t_draw_21_a_callout_says_what_the_hole_step_says() {
    for (step, rows) in [
        (hole(6.6, BLIND, COUNTERBORE, None), vec!["4× ⌀6.6 ↧10", "⌴ ⌀11 ↧6.4"]),
        (hole(6.6, BLIND, HoleStyle::Simple, None), vec!["4× ⌀6.6 ↧10"]),
        (hole(6.6, HoleDepth::Through, HoleStyle::Simple, None), vec!["4× ⌀6.6"]),
        (hole(6.6, HoleDepth::Through, COUNTERSINK, None), vec!["4× ⌀6.6", "⌵ ⌀12.6 × 90°"]),
        (hole(5.0, HoleDepth::Through, HoleStyle::Simple, Some("M6x1")), vec!["4× M6x1"]),
        (hole(5.0, BLIND, COUNTERBORE, Some("M6x1")), vec!["4× M6x1", "⌀5 ↧10", "⌴ ⌀11 ↧6.4"]),
    ] {
        let outcome = from_top(&four_holes(&step), callout(&step));
        assert_eq!(printed(&outcome), rows);
        let FeatureKind::Hole { diameter, .. } = step.kind else { unreachable!() };
        assert_eq!(value_and_text(&outcome), (diameter, rows.join(" ").as_str()));
    }
    let step = hole(6.6, BLIND, HoleStyle::Simple, None);
    let measured = Place { scale: 1.0 - 2e-15, ..FOUR[0] };
    let single = from_top(&plate(&step, &[measured]), callout(&step));
    assert_eq!(printed(&single), ["⌀6.6 ↧10"], "one has no count");
    assert_eq!(value_and_text(&single).0, 6.6, "the step's own number, not that of the wall");
}

/// The view is centred, so the first hole at (8, 8) lies at (-12, -2) from the top, and its rims at (-12, ±5) from the
/// front.
#[test]
fn t_draw_21_the_arrow_points_at_the_middle_of_the_hole() {
    let step = hole(6.0, HoleDepth::Through, COUNTERBORE, None);
    let model = four_holes(&step);
    let (wall, bore) = (format!("{}/side/1", step.id), format!("{}/counterbore/1", step.id));
    for (kind, radius) in [(at_edge("bottom", &wall), 3.0), (at_edge("top", &bore), 5.5), (at_face(&wall), 3.0)] {
        for text_at in [[-12.0, 30.0], [20.0, 40.0], [-50.0, -30.0], [-12.0, -2.0]] {
            let outcome = dimension_in(ViewDirection::Top, &model, text_at, kind.clone());
            let [[tip, direction]] = arrows(&outcome) else { panic!("{outcome:?}") };
            let middle = [tip[0] + direction[0] * radius, tip[1] + direction[1] * radius];
            assert_close(middle, [-12.0, -2.0], &format!("text at {text_at:?}"));
        }
    }
    let from_front = dimension_in(ViewDirection::Front, &model, [-12.0, 30.0], at_edge("top", &bore));
    assert_eq!(arrows(&from_front), [[[-12.0, 5.0], [0.0, -1.0]]], "seen from the side it ends on the axis");
}

#[test]
fn t_draw_21_every_shape_of_a_hole_leads_to_its_callout() {
    let step = hole(6.6, BLIND, COUNTERBORE, None);
    let mut model = four_holes(&step);
    let of = |role: &str| format!("{}/{role}/1", step.id);
    // Where a drill leaves a round shaft, the rim is no circle.
    let mut saddle = arc([8.0, 8.0, 0.0], 3.3, [0.0, 360.0], ["shaft", &of("side")]);
    (saddle.curve, saddle.radius) = (CurveKind::Other, None);
    model.parts[0].topology.bodies[0].edges.push(saddle);

    for (kind, radius) in [
        (at_edge("top", &of("counterbore")), 5.5),
        (at_edge(&of("counterbore_floor"), &of("side")), 3.3),
        (at_edge("shaft", &of("side")), 3.3),
        (at_face(&of("side")), 3.3),
        (at_face(&of("counterbore")), 5.5),
        (at_face(&of("counterbore_floor")), 3.3),
    ] {
        let outcome = from_top(&model, kind.clone());
        assert_eq!(printed(&outcome), ["4× ⌀6.6 ↧10", "⌴ ⌀11 ↧6.4"], "{kind:?}");
        let [[tip, _]] = arrows(&outcome) else { panic!("{outcome:?}") };
        assert!(((tip[0] + 12.0).hypot(tip[1] + 2.0) - radius).abs() < 1e-9, "{kind:?} at {tip:?}");
    }
}

#[test]
fn t_draw_21_repeats_of_a_step_count_and_halves_and_other_sizes_do_not() {
    let step = hole(6.6, HoleDepth::Through, HoleStyle::Simple, None);
    let places = [
        place("", 1, [8.0, 8.0]),
        place("row/copy/1/", 1, [16.0, 8.0]),
        place("row/copy/1x2/", 1, [24.0, 8.0]),
        place("moved/copy/1/row/copy/1/", 1, [32.0, 8.0]),
        place("cut/back/", 1, [8.0, 8.0]),
        place("cut/back/row/copy/1/", 1, [16.0, 8.0]),
        // The inner side of a wall lies around the hole, and is none.
        place("shell/inner/", 1, [8.0, 8.0]),
        Place { scale: 2.0, ..place("large/copy/1/", 1, [32.0, 12.0]) },
        Place { scale: 2.0, ..place("large/copy/1/", 2, [8.0, 12.0]) },
        Place { scale: 2.0, ..place("large/copy/1/", 3, [20.0, 12.0]) },
    ];
    let mut model = plate(&step, &places);
    let other = hole(6.6, HoleDepth::Through, HoleStyle::Simple, None);
    model.parts[0].topology.bodies[0].faces.push(cylinder(
        &format!("{}/side/1", other.id),
        [20.0, 5.0, 5.0],
        [0.0, 0.0, 1.0],
        3.3,
    ));
    model.features.push(other);
    for (copies, text) in [
        ("", "4× ⌀6.6"),
        ("moved/copy/1/row/copy/1/", "4× ⌀6.6"),
        ("cut/back/", "4× ⌀6.6"),
        ("large/copy/1/", "3× ⌀13.2"),
        ("shell/inner/", "⌀6.6"),
    ] {
        let outcome = from_top(&model, at_edge("bottom", &format!("{copies}{}/side/1", step.id)));
        assert_eq!(printed(&outcome), [text], "{copies:?}");
    }
}

#[test]
fn t_draw_21_a_round_shape_that_no_hole_step_made_shows_its_diameter() {
    let model = Model::part(block([40.0, 20.0, 10.0], 3.0));
    for kind in [at_edge("hole", "top"), at_face("hole")] {
        assert_eq!(value_and_text(&from_top(&model, kind)), (6.0, "⌀6"));
    }
    for kind in [at_edge("front", "top"), at_face("top")] {
        let reason = "a hole callout needs the round edge or the wall of a hole";
        assert_eq!(dangling(&from_top(&model, kind)), reason);
    }
    let step = hole(6.6, BLIND, COUNTERBORE, None);
    assert_eq!(dangling(&from_top(&model, callout(&step))), "the referenced shape no longer exists");
}

/// The slope is named after the edge that was there before, and so after the wall of the hole.
#[test]
fn t_draw_21_a_chamfer_at_a_hole_is_no_part_of_it() {
    let step = hole(6.6, BLIND, HoleStyle::Simple, None);
    let mut model = four_holes(&step);
    let wall = format!("{}/side/1", step.id);
    let slope = format!("bevel/chamfer/(top|{wall})");
    let body = &mut model.parts[0].topology.bodies[0];
    for (z, radius, between) in [(10.0, 4.3, ["top", slope.as_str()]), (9.0, 3.3, [slope.as_str(), wall.as_str()])] {
        body.edges.push(arc([8.0, 8.0, z], radius, [0.0, 360.0], between));
    }
    assert_eq!(printed(&from_top(&model, at_edge("top", &slope))), ["⌀8.6"], "the outer rim");
    assert_eq!(printed(&from_top(&model, at_edge(&slope, &wall))), ["4× ⌀6.6 ↧10"], "the rim at the wall");
}
