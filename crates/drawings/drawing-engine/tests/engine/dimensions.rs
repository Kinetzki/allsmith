//! What dimensions measure, and when they refuse to show a number.

use allsmith_doc_model::{DimensionKind, DimensionTarget, DisplayUnits, InstanceId, Transform, ViewDirection};
use allsmith_kernel_proto::{CurveKind, SurfaceKind, Topology};
use allsmith_sheet_model::{DimensionOutcome, ViewOutcome};

use crate::support::*;

fn assert_measures(topology: Topology, kind: DimensionKind, value: f64, text: &str) {
    let what = format!("{kind:?}");
    let outcome = dimension_in(ViewDirection::Front, &Model::part(topology), [0.0, -30.0], kind);
    let (measured, shown) = value_and_text(&outcome);
    assert!((measured - value).abs() < 1e-9, "{what} measures {measured}, not {value}");
    assert_eq!(shown, text, "{what}");
}

fn face(name: &str) -> allsmith_doc_model::ShapeRef {
    face_ref(name, &[])
}

fn edge(a: &str, b: &str) -> allsmith_doc_model::ShapeRef {
    edge_ref(&format!("{a}|{b}"), &[a, b])
}

#[test]
fn t_draw_03_dimensions_follow_the_model() {
    let cases = [
        (length(edge("bottom", "front")), "40", "55.5"),
        (distance(face("left"), face("right")), "40", "55.5"),
        (radial(edge("hole", "top")), "R3", "R4.25"),
        (diameter(face("hole")), "⌀6", "⌀8.5"),
    ];
    for (kind, before, after) in cases {
        let show = |size, radius| {
            let model = Model::part(block(size, radius));
            let outcome = dimension_in(ViewDirection::Top, &model, [0.0, -30.0], kind.clone());
            value_and_text(&outcome).1.to_owned()
        };
        assert_eq!(show([40.0, 20.0, 10.0], 3.0), before);
        assert_eq!(show([55.5, 20.0, 10.0], 4.25), after);
    }

    for (degrees, text) in [(30.0, "30°"), (41.25, "41.25°")] {
        assert_measures(wedge(degrees), angle(face("bottom"), face("ramp")), degrees, text);
    }
}

#[test]
fn t_draw_03_lengths_are_shown_in_the_units_of_the_project() {
    let model = Model::part(block([50.8, 20.0, 10.0], 3.175));
    let expected = [
        (length(edge("bottom", "front")), 50.8, "2"),
        (distance(face("back"), face("front")), 20.0, "0.787"),
        (radial(edge("hole", "top")), 3.175, "R0.125"),
        (diameter(face("hole")), 6.35, "⌀0.25"),
        (angle(face("left"), face("front")), 90.0, "90°"),
    ];
    let dimensions = expected.iter().map(|(kind, ..)| dimension(1, [0.0, -30.0], kind.clone())).collect();
    let drawing = drawing(vec![view(1, [0.0, 0.0], base(ViewDirection::Top))], dimensions);
    let sheet =
        allsmith_drawing_engine::render(&drawing, DisplayUnits::Inches, &model, &FakeKernel::of(&model)).unwrap();

    assert_eq!(sheet.units, DisplayUnits::Inches);
    let ViewOutcome::Drawn { dimensions, .. } = &sheet.views[0].outcome else { panic!("the view failed") };
    for (dimension, (kind, value, text)) in dimensions.iter().zip(expected) {
        let (measured, shown) = value_and_text(&dimension.outcome);
        assert!((measured - value).abs() < 1e-9, "{kind:?} measures {measured}");
        assert_eq!(shown, text, "{kind:?}");
    }
}

#[test]
fn t_draw_03_linear_dimensions_measure_square_to_the_shapes() {
    let part = || block([40.0, 20.0, 10.0], 3.0);
    for (kind, value, text) in [
        (distance(face("back"), face("front")), 20.0, "20"),
        (distance(edge("front", "top"), face("bottom")), 10.0, "10"),
        (distance(face("hole"), face("left")), 30.0, "30"),
        (distance(edge("hole", "top"), face("right")), 10.0, "10"),
        (distance(edge("hole", "top"), edge("bottom", "hole")), 10.0, "10"),
        (distance(edge("front", "left"), face("hole")), 30.0, "30"),
        (distance(face("top"), face("top")), 0.0, "0"),
        (distance(edge("front", "top"), edge("front", "top")), 0.0, "0"),
    ] {
        assert_measures(part(), kind, value, text);
    }
}

#[test]
fn t_draw_03_linear_dimensions_leave_out_what_lies_along_the_line_of_sight() {
    let part = || block([40.0, 20.0, 10.0], 3.0);
    let rims = || {
        let rim = |centre, name| arc(centre, 3.0, [0.0, 360.0], [name, "wall"]);
        topology(vec![], vec![rim([0.0; 3], "low"), rim([30.0, 0.0, 6.0], "high")])
    };
    let none = None;
    for (topology, kind, [front, right, top, isometric]) in [
        (
            part(),
            distance(edge("front", "left"), edge("back", "right")),
            [Some("40"), Some("20"), Some("44.72"), Some("44.72")],
        ),
        (part(), distance(edge("front", "left"), face("hole")), [Some("30"), Some("5"), Some("30.41"), Some("30.41")]),
        (part(), distance(edge("hole", "top"), edge("front", "top")), [none, Some("5"), Some("5"), Some("5")]),
        (part(), distance(edge("hole", "top"), edge("bottom", "hole")), [Some("10"), Some("10"), none, Some("10")]),
        (part(), length(edge("front", "left")), [Some("10"), Some("10"), none, Some("10")]),
        (wedge(30.0), length(edge("front", "ramp")), [Some("46.19"), Some("23.09"), Some("40"), Some("46.19")]),
        (
            rims(),
            distance(edge("low", "wall"), edge("high", "wall")),
            [Some("30.59"), Some("6"), Some("30"), Some("30.59")],
        ),
    ] {
        let model = Model::part(topology);
        for (direction, text) in [
            (ViewDirection::Front, front),
            (ViewDirection::Right, right),
            (ViewDirection::Top, top),
            (ViewDirection::Isometric, isometric),
        ] {
            let what = format!("{direction:?} {kind:?}");
            let outcome = dimension_in(direction, &model, [3.0, -30.0], kind.clone());
            let Some(text) = text else {
                let reason = "this view looks straight along the measured distance; a view from the side shows it";
                assert_eq!(dangling(&outcome), reason, "{what}");
                continue;
            };
            assert_eq!(value_and_text(&outcome).1, text, "{what}");
            let DimensionOutcome::Value { value, arrows, .. } = &outcome else { unreachable!() };
            if direction != ViewDirection::Isometric {
                let [[from, _], [to, _]] = arrows[..] else { panic!("{what}: {arrows:?}") };
                let drawn = (to[0] - from[0]).hypot(to[1] - from[1]);
                assert!((drawn - value).abs() < 1e-9, "{what}: {value} on a line of {drawn}");
            }
        }
    }
}

/// Two faces 5 apart that rise at 30° along X.
#[test]
fn t_draw_03_faces_are_measured_where_the_view_shows_them_from_the_side_or_straight_ahead() {
    let (sin, cos) = 30f64.to_radians().sin_cos();
    let slab = || {
        let faces = vec![
            plane("under", [0.0; 3], [sin, 0.0, -cos]),
            plane("upper", [-5.0 * sin, 0.0, 5.0 * cos], [-sin, 0.0, cos]),
        ];
        topology(faces, vec![line([0.0; 3], [40.0 * cos, 0.0, 40.0 * sin], ["under", "wall"])])
    };
    for (direction, text) in [
        (ViewDirection::Front, Some("5")),
        (ViewDirection::Right, None),
        (ViewDirection::Top, None),
        (ViewDirection::Isometric, Some("5")),
    ] {
        let outcome =
            dimension_in(direction, &Model::part(slab()), [3.0, -30.0], distance(face("under"), face("upper")));
        match text {
            Some(text) => assert_eq!(value_and_text(&outcome).1, text, "{direction:?}"),
            None => assert_eq!(
                dangling(&outcome),
                "this view shows the flat face at an angle; a view along the face shows the distance",
                "{direction:?}"
            ),
        }
    }
}

/// Agents type the direction of a section with a few decimals, so shapes that belong end-on or
/// edge-on are a little off.
#[test]
fn t_draw_03_a_view_that_is_slightly_off_measures_like_an_exact_one() {
    let half_turn = 2.5e-4f64;
    let tilted = Transform { translation: [0.0; 3], rotation: [half_turn.sin(), 0.0, 0.0, half_turn.cos()] };
    let part = TestPart { instance: None, topology: block([40.0, 20.0, 10.0], 3.0), transform: tilted };
    let model = Model { parts: vec![part], ..Model::default() };
    for (direction, kind, text) in [
        (ViewDirection::Front, distance(face("bottom"), face("top")), "10"),
        (ViewDirection::Top, distance(face("bottom"), face("top")), "10"),
        (ViewDirection::Top, distance(edge("front", "left"), face("hole")), "30.41"),
        (ViewDirection::Front, length(edge("front", "left")), "10"),
    ] {
        let outcome = dimension_in(direction, &model, [3.0, -30.0], kind.clone());
        assert_eq!(value_and_text(&outcome).1, text, "{direction:?} {kind:?}");
    }
}

#[test]
fn t_draw_03_angles_cover_0_to_180_degrees() {
    let hinge = |x: f64, z: f64| {
        let edges = vec![line([0.0; 3], [10.0, 0.0, 0.0], ["a", "b"]), line([x, 0.0, z], [0.0; 3], ["a", "c"])];
        topology(vec![], edges)
    };
    let between_edges = || angle(edge("a", "b"), edge("a", "c"));
    for (degrees, text) in [(30.0f64, "30°"), (90.0, "90°"), (120.0, "120°"), (179.5, "179.5°")] {
        let (sin, cos) = degrees.to_radians().sin_cos();
        assert_measures(hinge(8.0 * cos, 8.0 * sin), between_edges(), degrees, text);
    }

    let parallel = topology(
        vec![],
        vec![line([0.0; 3], [10.0, 0.0, 0.0], ["a", "b"]), line([9.0, 0.0, 5.0], [0.0, 0.0, 5.0], ["a", "c"])],
    );
    assert_measures(parallel, between_edges(), 0.0, "0°");

    let block = || block([40.0, 20.0, 10.0], 3.0);
    assert_measures(block(), angle(face("top"), face("right")), 90.0, "90°");
    assert_measures(block(), angle(face("top"), face("bottom")), 0.0, "0°");
    assert_measures(wedge(30.0), angle(face("ramp"), face("wall")), 60.0, "60°");
    assert_measures(wedge(30.0), angle(edge("front", "ramp"), face("bottom")), 30.0, "30°");
    assert_measures(wedge(30.0), angle(face("wall"), edge("front", "ramp")), 60.0, "60°");
}

#[test]
fn t_draw_03_faces_radii_and_angles_have_the_same_value_in_every_view() {
    for direction in [
        ViewDirection::Front,
        ViewDirection::Right,
        ViewDirection::Top,
        ViewDirection::Bottom,
        ViewDirection::Isometric,
    ] {
        for (kind, text) in [
            (distance(face("left"), face("right")), "40"),
            (diameter(edge("hole", "top")), "⌀6"),
            (radial(face("hole")), "R3"),
            (angle(face("front"), face("left")), "90°"),
        ] {
            let model = Model::part(block([40.0, 20.0, 10.0], 3.0));
            for text_at in [[0.0, 0.0], [10.0, 0.0], [0.0, 25.0], [-37.0, 12.0]] {
                let outcome = dimension_in(direction, &model, text_at, kind.clone());
                assert_eq!(value_and_text(&outcome).1, text, "{direction:?} {kind:?}");
                let DimensionOutcome::Value { lines, arrows, .. } = outcome else { unreachable!() };
                assert!(lines.iter().chain(&arrows).flatten().flatten().all(|value| value.is_finite()));
                assert!(arrows.iter().all(|[_, direction]| (direction[0].hypot(direction[1]) - 1.0).abs() < 1e-9));
            }
        }
    }
}

#[test]
fn t_draw_03_the_sheet_scale_does_not_change_the_number() {
    let mut drawing = drawing(
        vec![view(1, [0.0, 0.0], base(ViewDirection::Front))],
        vec![dimension(1, [0.0, -30.0], distance(face("left"), face("right")))],
    );
    drawing.sheet.scale = 0.5;
    let (sheet, _) = render_with(&drawing, &Model::part(block([40.0, 20.0, 10.0], 3.0)));
    let ViewOutcome::Drawn { dimensions, .. } = &sheet.views[0].outcome else { panic!("failed") };
    assert_eq!(value_and_text(&dimensions[0].outcome), (40.0, "40"));
}

#[test]
fn t_draw_03_assembly_dimensions_use_each_instance_where_it_stands() {
    let (first, second) = (InstanceId::new(), InstanceId::new());
    let quarter_turn = std::f64::consts::FRAC_1_SQRT_2;
    // Turned by 90° around Z, the second block's left face looks along -Y, at y = 50.
    let turned = Transform { translation: [70.0, 50.0, 0.0], rotation: [0.0, 0.0, quarter_turn, quarter_turn] };
    let part = |instance, transform| TestPart {
        instance: Some(instance),
        topology: block([40.0, 20.0, 10.0], 3.0),
        transform,
    };
    let model = Model { parts: vec![part(first, Transform::IDENTITY), part(second, turned)], ..Model::default() };
    let on = |instance, name| DimensionTarget { instance: Some(instance), shape: face(name) };
    let measure = |a, b| dimension_in(ViewDirection::Top, &model, [0.0, 0.0], DimensionKind::Linear { a, b: Some(b) });

    assert_eq!(value_and_text(&measure(on(first, "back"), on(second, "left"))).1, "30");
    assert_eq!(value_and_text(&measure(on(first, "left"), on(second, "back"))).1, "50");
    assert_eq!(
        dangling(&measure(on(first, "left"), on(InstanceId::new(), "left"))),
        "the view no longer shows the part that was measured"
    );
}

#[test]
fn t_draw_09_an_exploded_view_shows_sizes_and_angles_but_no_distance_between_parts() {
    let [first, second] = [(); 2].map(|()| InstanceId::new());
    let part = |instance, y| TestPart {
        instance: Some(instance),
        topology: block([40.0, 20.0, 10.0], 3.0),
        transform: Transform { translation: [0.0, y, 0.0], ..Transform::IDENTITY },
    };
    let on = |instance, shape| DimensionTarget { instance: Some(instance), shape };
    let between = |a, b| DimensionKind::Linear { a, b: Some(b) };
    let (rim, long) = (edge("hole", "top"), edge("bottom", "front"));
    let sizes = [
        (DimensionKind::Linear { a: on(second, long), b: None }, "40"),
        (between(on(second, face("left")), on(second, face("right"))), "40"),
        (DimensionKind::Radial { edge: on(second, rim.clone()) }, "R3"),
        (DimensionKind::Diameter { edge: on(second, rim) }, "⌀6"),
        (DimensionKind::Angle { a: on(first, face("left")), b: on(second, face("front")) }, "90°"),
    ];
    let apart = between(on(first, face("back")), on(second, face("front")));
    let gone = between(on(first, face("back")), on(InstanceId::new(), face("front")));

    for ways in [vec![(second, [0.0, 7.0, 25.0])], vec![(first, [0.0, 7.0, 25.0]), (second, [0.0, 7.0, 25.0])]] {
        let (parts, ways) = (vec![part(first, 0.0), part(second, 50.0)], ways.into_iter().collect());
        let model = Model { parts, ways, ..Model::default() };
        let measure = |share, kind: &DimensionKind| {
            dimension_on(exploded(ViewDirection::Top, share), &model, [0.0, 0.0], kind.clone())
        };
        for share in [0.0, 0.5, 1.0] {
            for (kind, text) in &sizes {
                assert_eq!(value_and_text(&measure(share, kind)).1, *text, "{kind:?} at {share}");
            }
            assert_eq!(dangling(&measure(share, &gone)), "the view no longer shows the part that was measured");
        }
        assert_eq!(value_and_text(&measure(0.0, &apart)).1, "30");
        for share in [0.5, 1.0] {
            assert_eq!(
                dangling(&measure(share, &apart)),
                "this view shows the parts pulled apart; a view that is not exploded shows the distance between them"
            );
        }
    }
}

#[test]
fn t_draw_04_a_lost_or_ambiguous_reference_shows_no_number() {
    let model = Model::part(block([40.0, 20.0, 10.0], 3.0));
    let outcome = dimension_in(ViewDirection::Front, &model, [0.0, 0.0], distance(face("left"), face("gone")));
    assert_eq!(dangling(&outcome), "the referenced shape no longer exists");

    let mut split = block([40.0, 20.0, 10.0], 3.0);
    let twin = split.bodies[0].faces[0].clone();
    split.bodies[0].faces.push(twin);
    let outcome =
        dimension_in(ViewDirection::Front, &Model::part(split), [0.0, 0.0], distance(face("left"), face("right")));
    assert_eq!(dangling(&outcome), "the reference now matches several shapes");
}

#[test]
fn t_draw_04_shapes_that_cannot_be_measured_that_way_show_no_number() {
    let part = || {
        let mut topology = block([40.0, 20.0, 10.0], 3.0);
        let body = &mut topology.bodies[0];
        let mut spline = line([0.0; 3], [5.0, 5.0, 5.0], ["x", "y"]);
        spline.curve = CurveKind::Other;
        body.edges.push(spline);
        body.faces.push(shape_face("cone", SurfaceKind::Cone, [0.0; 3], [0.0, 0.0, 1.0], Some(4.0)));
        body.faces.push(shape_face("blob", SurfaceKind::Other, [0.0; 3], [0.0, 0.0, 1.0], None));
        body.faces.push(plane("slope", [0.0; 3], [1.0, 0.0, 1.0]));
        topology
    };
    for (kind, reason) in [
        (length(face("top")), "a length needs a straight edge, or a second shape to measure to"),
        (length(edge("hole", "top")), "a length needs a straight edge"),
        (
            distance(face("top"), face("slope")),
            "the two shapes are not parallel, so there is no single distance between them",
        ),
        (
            distance(edge("front", "left"), face("top")),
            "the two shapes are not parallel, so there is no single distance between them",
        ),
        (
            distance(edge("front", "left"), edge("front", "top")),
            "the two shapes are not parallel, so there is no single distance between them",
        ),
        (distance(edge("x", "y"), face("top")), "a distance needs straight, flat or round shapes"),
        (distance(face("blob"), face("top")), "a distance needs straight, flat or round shapes"),
        (radial(edge("front", "top")), "a radius or diameter needs a circular edge or a round face"),
        (diameter(face("top")), "a radius or diameter needs a circular edge or a round face"),
        (diameter(face("cone")), "this face has no single radius; dimension one of its circular edges instead"),
        (angle(edge("hole", "top"), face("top")), "an angle needs straight edges or flat faces"),
        (angle(face("top"), face("hole")), "an angle needs straight edges or flat faces"),
    ] {
        let what = format!("{kind:?}");
        let outcome = dimension_in(ViewDirection::Front, &Model::part(part()), [0.0, 0.0], kind);
        assert_eq!(dangling(&outcome), reason, "{what}");
    }
}

#[test]
fn t_draw_04_invalid_geometry_shows_no_number() {
    let mut broken = block([40.0, 20.0, 10.0], 3.0);
    broken.bodies[0].faces[6].radius = Some(f64::NAN);
    broken.bodies[0].faces[0].direction = [0.0; 3];
    let model = Model::part(broken);
    for kind in [radial(face("hole")), distance(face("left"), face("right"))] {
        let outcome = dimension_in(ViewDirection::Front, &model, [0.0, 0.0], kind);
        assert_eq!(dangling(&outcome), "the measured shape has invalid geometry");
    }
}

/// S28 with the real resolver.
#[test]
fn t_seam_28_removing_a_dimensioned_face_leaves_the_other_dimensions_alone() {
    let drawing = drawing(
        vec![view(1, [100.0, 100.0], base(ViewDirection::Top))],
        vec![
            dimension(1, [0.0, 20.0], distance(face("left"), face("right"))),
            dimension(1, [30.0, 20.0], diameter(face("hole"))),
            dimension(1, [0.0, 30.0], distance(face("hole"), face("left"))),
        ],
    );
    let texts = |topology: Topology| -> Vec<Option<String>> {
        let (sheet, _) = render_with(&drawing, &Model::part(topology));
        let ViewOutcome::Drawn { dimensions, .. } = &sheet.views[0].outcome else { panic!("failed") };
        let text = |outcome: &DimensionOutcome| match outcome {
            DimensionOutcome::Value { text, .. } => Some(text.clone()),
            DimensionOutcome::Dangling { .. } => None,
        };
        dimensions.iter().map(|dimension| text(&dimension.outcome)).collect()
    };
    let whole = block([40.0, 20.0, 10.0], 3.0);
    let mut without_hole = whole.clone();
    without_hole.bodies[0].faces.retain(|face| face.reference.name != "hole");
    without_hole.bodies[0].edges.retain(|edge| !edge.reference.neighbors.contains(&"hole".to_owned()));

    assert_eq!(texts(whole), [Some("40".to_owned()), Some("⌀6".to_owned()), Some("30".to_owned())]);
    assert_eq!(texts(without_hole), [Some("40".to_owned()), None, None]);
}
