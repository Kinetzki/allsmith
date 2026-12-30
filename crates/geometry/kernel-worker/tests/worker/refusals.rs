use std::f64::consts::{FRAC_PI_2, PI};

use allsmith_doc_model::{
    AxisRef, BodyOperation, BooleanOperation, Feature, FeatureId, FeatureKind, HoleDepth, HoleStyle, PlaneRef, ShapeRef,
};
use allsmith_kernel_proto::{KernelError, KernelRequest, KernelResponse, Piece, StateId, Tolerance};

use crate::{
    checks::{assert_close, assert_part},
    part::{GROUND, Kernel, Part, first_body, near},
    shapes::{CUT, INTERSECT, JOIN, add_block, block, extrude},
};

fn reason(part: &mut Part, kind: FeatureKind) -> String {
    match part.try_add(kind.clone()) {
        Err(KernelError::Rejected { reason }) => reason,
        other => panic!("{kind:?} gave {other:?}"),
    }
}

#[test]
fn t_worker_03_impossible_geometry_is_refused_and_the_worker_goes_on() {
    let (mut part, first) = block();
    let sketch = part.sketch(GROUND, |draw| {
        draw.rectangle([0.0, 0.0], [5.0, 5.0]);
    });
    let edges = vec![part.edge_at([10.0, 0.0, 15.0])];
    let openings = vec![part.face_facing([0.0, 0.0, 1.0])];
    let new = BodyOperation::NewBody;
    let far = part.sketch(GROUND, |draw| {
        draw.rectangle([50.0, 50.0], [60.0, 60.0]);
    });
    let hole = |diameter: f64, depth: HoleDepth, style: HoleStyle| FeatureKind::Hole {
        sketch,
        diameter,
        depth,
        style,
        thread: None,
        target: None,
    };
    let blind = |depth: f64| HoleDepth::Blind { depth };
    let refused = [
        FeatureKind::Fillet { edges: edges.clone(), radius: 50.0 },
        FeatureKind::Fillet { edges: edges.clone(), radius: 0.0 },
        FeatureKind::Fillet { edges: edges.clone(), radius: f64::NAN },
        FeatureKind::Fillet { edges: vec![], radius: 1.0 },
        FeatureKind::Chamfer { edges, distance: 40.0, second: None },
        FeatureKind::Shell { openings: openings.clone(), thickness: 6.0, outward: false },
        FeatureKind::Shell { openings, thickness: 0.0, outward: false },
        extrude(sketch, 0.0, new),
        extrude(sketch, -1.0, new),
        extrude(sketch, f64::INFINITY, new),
        extrude(FeatureId::new(), 1.0, new),
        extrude(far, 10.0, CUT),
        extrude(far, 10.0, INTERSECT),
        extrude(sketch, 10.0, BodyOperation::Cut { target: Some(first_body(sketch)) }),
        FeatureKind::Revolve { sketch, axis: AxisRef::Z, angle: 360.0, operation: new },
        FeatureKind::Revolve { sketch, axis: AxisRef::X, angle: 0.0, operation: new },
        FeatureKind::Revolve { sketch, axis: AxisRef::X, angle: 361.0, operation: new },
        FeatureKind::Loft { profiles: vec![sketch], ruled: true, operation: new },
        FeatureKind::Sweep { profile: sketch, path: FeatureId::new(), operation: new },
        hole(4.0, blind(10.0), HoleStyle::Simple),
        FeatureKind::LinearPattern { source: vec![sketch], axis: AxisRef::X, spacing: 1.0, count: 2, second: None },
        FeatureKind::LinearPattern { source: vec![first], axis: AxisRef::X, spacing: 0.0, count: 2, second: None },
        FeatureKind::LinearPattern { source: vec![first], axis: AxisRef::X, spacing: 1.0, count: 0, second: None },
        FeatureKind::LinearPattern {
            source: vec![first],
            axis: AxisRef::X,
            spacing: 1.0,
            count: 1_000_000,
            second: None,
        },
        FeatureKind::CircularPattern { source: vec![first], axis: AxisRef::Z, angle: -90.0, count: 2 },
        FeatureKind::Boolean { target: first_body(first), tools: vec![], operation: BooleanOperation::Union },
        FeatureKind::Boolean {
            target: first_body(first),
            tools: vec![first_body(first)],
            operation: BooleanOperation::Union,
        },
    ];
    for kind in refused {
        assert!(!reason(&mut part, kind).is_empty());
        assert_close(part.volume(), 6000.0);
    }
    part.add(extrude(far, 10.0, JOIN));
    assert_close(part.volume(), 7000.0);
}

#[test]
fn t_worker_03_a_wall_as_thick_as_a_rounding_is_refused_with_a_way_out() {
    let mut part = Part::new();
    add_block(&mut part, [0.0, 0.0], [80.0, 50.0], 28.0, BodyOperation::NewBody);
    let corner = part.edge_at([80.0, 50.0, 14.0]);
    part.add(FeatureKind::Fillet { edges: vec![corner], radius: 2.5 });
    let openings = vec![part.face_facing([0.0, 0.0, 1.0])];
    let mut shell = |thickness: f64| {
        let kind = FeatureKind::Shell { openings: openings.clone(), thickness, outward: false };
        part.try_add(kind)
    };
    let refused = shell(2.5);
    assert!(matches!(&refused, Err(KernelError::Rejected { reason }) if reason.contains("rounding")), "{refused:?}");
    let refused = shell(30.0);
    assert!(matches!(&refused, Err(KernelError::Rejected { reason }) if !reason.contains("rounding")), "{refused:?}");
    shell(2.4).unwrap();
}

#[test]
fn t_worker_03_impossible_holes_are_refused() {
    let (mut part, _) = block();
    let sketch = part.sketch(PlaneRef::Xy { offset: 30.0 }, |draw| {
        draw.point([5.0, 10.0]);
    });
    let mut refuse = |diameter: f64, depth: f64, style: HoleStyle| {
        let depth = HoleDepth::Blind { depth };
        reason(&mut part, FeatureKind::Hole { sketch, diameter, depth, style, thread: None, target: None })
    };
    refuse(0.0, 5.0, HoleStyle::Simple);
    refuse(4.0, 0.0, HoleStyle::Simple);
    refuse(4.0, 5.0, HoleStyle::Counterbore { diameter: 3.0, depth: 2.0 });
    refuse(4.0, 5.0, HoleStyle::Counterbore { diameter: 8.0, depth: 6.0 });
    refuse(4.0, 5.0, HoleStyle::Countersink { diameter: 8.0, angle: 0.0 });
    refuse(4.0, 5.0, HoleStyle::Countersink { diameter: 8.0, angle: 10.0 });
    assert_close(part.volume(), 6000.0);
}

/// Such a tool only marks the face it stands on.
#[test]
fn t_worker_03_a_cut_that_leads_away_from_the_body_is_refused() {
    let (mut part, _) = block();
    let top = part.face_facing([0.0, 0.0, 1.0]);
    let above = part.sketch(PlaneRef::on(top), |draw| {
        draw.circle([0.0, 0.0], 2.0);
    });
    let below = part.sketch(GROUND, |draw| {
        draw.point([5.0, 10.0]);
    });
    let hole = FeatureKind::Hole {
        sketch: below,
        diameter: 4.0,
        depth: HoleDepth::Blind { depth: 10.0 },
        style: HoleStyle::Simple,
        thread: None,
        target: None,
    };
    for kind in [extrude(above, 5.0, CUT), hole] {
        assert_eq!(reason(&mut part, kind), "the cut does not touch the body");
        assert_part(&part, 1, 6000.0);
    }
}

#[test]
fn t_worker_03_a_shell_of_separate_pieces_is_refused_with_the_reason() {
    let mut part = Part::new();
    let sketch = part.sketch(GROUND, |draw| {
        draw.rectangle([0.0, 0.0], [10.0, 10.0]);
        draw.rectangle([20.0, 0.0], [30.0, 10.0]);
    });
    part.add(extrude(sketch, 10.0, BodyOperation::NewBody));
    let top = part.face(|face| near(face.origin, [5.0, 5.0, 10.0])).reference;
    let text = reason(&mut part, FeatureKind::Shell { openings: vec![top], thickness: 1.0, outward: false });
    assert!(text.contains("separate pieces") && text.contains("one connected body"), "{text}");
}

/// Both profiles reach 5 mm to each side of the path, so their inner side would run backwards
/// through a tighter turn. OCCT takes the solid that a round one makes there for valid.
#[test]
fn t_worker_03_a_path_that_turns_too_tightly_is_refused_with_both_sizes() {
    for (is_round, clockwise) in [(true, true), (true, false), (false, true), (false, false)] {
        let mut part = Part::new();
        let profile = part.sketch(GROUND, |draw| {
            if is_round {
                draw.circle([0.0, 0.0], 5.0);
            } else {
                draw.rectangle([-5.0, -5.0], [5.0, 5.0]);
            }
        });
        let mut sweep = |radius: f64| {
            let side = if clockwise { 1.0 } else { -1.0 };
            let path = part.sketch(PlaneRef::Xz { offset: 0.0 }, |draw| {
                let (low, high) = ([0.0, 20.0], [side * radius, 20.0 + radius]);
                draw.line([0.0, 0.0], low);
                if clockwise {
                    draw.arc([radius, 20.0], high, low);
                } else {
                    draw.arc([-radius, 20.0], low, high);
                }
                draw.line(high, [side * (radius + 20.0), 20.0 + radius]);
            });
            part.try_add(FeatureKind::Sweep { profile, path, operation: BodyOperation::NewBody })
        };
        for radius in [2.0, 4.9] {
            let refused = sweep(radius);
            let fits = |reason: &str| reason.contains(&format!("{radius} mm")) && reason.contains("5 mm");
            assert!(matches!(&refused, Err(KernelError::Rejected { reason }) if fits(reason)), "{refused:?}");
        }
        sweep(6.0).unwrap();
        let area = if is_round { 25.0 * PI } else { 100.0 };
        assert_part(&part, 1, area * (40.0 + 6.0 * FRAC_PI_2));
    }
}

#[test]
fn t_worker_03_a_path_away_from_its_profile_is_refused_with_the_distance() {
    let mut part = Part::new();
    let profile = part.sketch(PlaneRef::Yz { offset: 0.0 }, |draw| {
        draw.rectangle([-2.0, -2.0], [2.0, 2.0]);
    });
    let crossing = part.sketch(GROUND, |draw| {
        draw.line([-60.0, 0.0], [50.0, 0.0]);
    });
    let beside = part.sketch(GROUND, |draw| {
        draw.circle([30.0, 0.0], 10.0);
    });
    for (path, distance) in [(crossing, "50 mm"), (beside, "20 mm")] {
        let sweep = FeatureKind::Sweep { profile, path, operation: BodyOperation::NewBody };
        let text = reason(&mut part, sweep);
        assert!(text.contains("the plane of the profile") && text.contains(distance), "{text}");
    }
}

#[test]
fn profiles_that_bound_no_clear_area_are_refused() {
    let mut open = Part::new();
    let sketch = open.sketch(GROUND, |draw| {
        draw.line([0.0, 0.0], [10.0, 0.0]);
        draw.line([10.0, 0.0], [10.0, 10.0]);
    });
    let text = reason(&mut open, extrude(sketch, 5.0, BodyOperation::NewBody));
    assert!(text.contains("open"), "{text}");

    let mut crossing = Part::new();
    let sketch = crossing.sketch(GROUND, |draw| {
        draw.rectangle([0.0, 0.0], [10.0, 10.0]);
        draw.rectangle([5.0, 5.0], [15.0, 15.0]);
    });
    reason(&mut crossing, extrude(sketch, 5.0, BodyOperation::NewBody));

    let mut empty = Part::new();
    let sketch = empty.sketch(GROUND, |_| {});
    let text = reason(&mut empty, extrude(sketch, 5.0, BodyOperation::NewBody));
    assert!(text.contains("no closed profile"), "{text}");
}

#[test]
fn a_profile_across_its_axis_is_refused() {
    let mut part = Part::new();
    let sketch = part.sketch(PlaneRef::Xz { offset: 0.0 }, |draw| {
        draw.circle([1.0, 0.0], 3.0);
    });
    let revolve = FeatureKind::Revolve { sketch, axis: AxisRef::Z, angle: 360.0, operation: BodyOperation::NewBody };
    assert!(reason(&mut part, revolve).contains("crosses the axis"));
}

#[test]
fn changing_a_part_without_a_body_is_refused() {
    let mut part = Part::new();
    let sketch = part.sketch(GROUND, |draw| {
        draw.rectangle([0.0, 0.0], [5.0, 5.0]);
    });
    assert!(reason(&mut part, extrude(sketch, 5.0, CUT)).contains("no body"));
}

#[test]
fn unknown_states_are_reported_for_every_request() {
    let kernel = Kernel::default();
    let state = StateId([9; 32]);
    let (part, _) = block();
    let mut item = part.placed("lost", [0.0; 3]);
    item.state = state;
    let piece = Piece { item: item.clone(), shape: None };
    let feature = Box::new(Feature::new(extrude(FeatureId::new(), 1.0, JOIN)));
    for request in [
        KernelRequest::Topology { state },
        KernelRequest::Tessellate { state, tolerance: Tolerance::default() },
        KernelRequest::Build { input: Some(state), output: StateId([1; 32]), feature, import: None },
        KernelRequest::Interference { items: vec![item], groups: vec![0], gap: 0.0, from: 0 },
        KernelRequest::Measure { pieces: Box::new([piece.clone(), piece]) },
    ] {
        assert_eq!(kernel.call(request), Err(KernelError::UnknownState));
    }
}

#[test]
fn building_the_same_state_again_answers_from_memory() {
    let (part, _) = block();
    let feature = Box::new(Feature::new(extrude(FeatureId::new(), 1.0, JOIN)));
    let known = KernelRequest::Build { input: None, output: part.state.unwrap(), feature, import: None };
    assert_eq!(part.kernel.call(known), Ok(KernelResponse::Built { sketch_plane: None, remark: None }));
}

#[test]
fn a_lost_reference_names_itself() {
    let (mut part, _) = block();
    let gone = ShapeRef { name: format!("{}/cap/end", FeatureId::new()), ..part.face_facing([0.0, 0.0, 1.0]) };
    let shell = FeatureKind::Shell { openings: vec![gone.clone()], thickness: 1.0, outward: false };
    assert_eq!(part.try_add(shell), Err(KernelError::RefLost { reference: gone }));
    add_block(&mut part, [0.0, 0.0], [1.0, 1.0], 1.0, CUT);
}
