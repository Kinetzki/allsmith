mod common;

use std::collections::BTreeMap;

use allsmith_assembly_solver::{CarriedOver, carry_over, displaced};
use allsmith_doc_model::{FrameRef, InstanceId, JointFrame, JointMotion, Transform};
use allsmith_kernel_proto::{EdgeInfo, FaceInfo, Topology};
use common::{Fixture, QUARTER_TURN_Z, flat_face, moved, on_edge, on_face, round_edge, topology};

const UP: [f64; 3] = [0.0, 0.0, 1.0];

/// What becomes of a joint at the edge "rim" or the face "seat" of an instance that gets a part with these.
fn over(at: &FrameRef, new: &Topology) -> Result<FrameRef, String> {
    let old = topology(vec![flat_face("seat", [0.0, 0.0, 5.0], UP)], vec![round_edge("rim", [1.0, 2.0, 3.0], UP, 1.5)]);
    let mut fixture = Fixture::new();
    let base = fixture.instance(true, Transform::IDENTITY);
    let screw = fixture.instance(false, Transform::IDENTITY);
    fixture.joint((base, FrameRef::Origin), (screw, at.clone()), true, JointMotion::Rigid);
    let CarriedOver { joints, mut lost } = carry_over(&fixture.assembly, screw, Some(&old), new);
    match &joints[..] {
        [joint] => {
            assert_eq!(joint.parent, fixture.assembly.joints[0].parent);
            assert_eq!((joint.id, joint.flip), (fixture.assembly.joints[0].id, true));
            Ok(joint.child.at.clone())
        }
        _ => {
            let (joint, reason) = lost.remove(0);
            assert_eq!(joint, fixture.assembly.joints[0].id);
            Err(reason)
        }
    }
}

fn tilted(degrees: f64) -> [f64; 3] {
    let (sine, cosine) = degrees.to_radians().sin_cos();
    [0.0, sine, cosine]
}

#[test]
fn t_joint_07_a_joint_goes_over_to_the_one_shape_at_the_same_place() {
    let rim = |name, middle, axis, radius| round_edge(name, middle, axis, radius);
    let here = [1.0, 2.0, 3.0];
    let none = "the new part has no such edge there";
    let edges: [(&str, Vec<EdgeInfo>, Result<&str, &str>); 10] = [
        ("under another name", vec![rim("other", here, UP, 1.5), rim("far", [9.0; 3], UP, 1.5)], Ok("other")),
        ("of another size, but alone", vec![rim("wide", here, UP, 4.0)], Ok("wide")),
        ("a hair beside it", vec![rim("near", [1.0, 2.0, 3.009], UP, 1.5)], Ok("near")),
        ("beside it", vec![rim("beside", [1.0, 2.0, 3.02], UP, 1.5)], Err(none)),
        ("hardly tilted", vec![rim("almost", here, tilted(0.05), 1.5)], Ok("almost")),
        ("tilted", vec![rim("tilted", here, tilted(0.2), 1.5)], Err(none)),
        ("the other way round", vec![rim("back", here, [0.0, 0.0, -1.0], 1.5)], Err(none)),
        ("a ring as before", vec![rim("outer", here, UP, 3.0), rim("inner", here, UP, 1.505)], Ok("inner")),
        (
            "a ring that is all new",
            vec![rim("outer", here, UP, 3.0), rim("inner", here, UP, 2.0)],
            Err("the new part has 2 such edges there, and only one can be meant"),
        ),
        ("nothing", vec![], Err(none)),
    ];
    for (case, edges, expected) in edges {
        let expected = expected.map(on_edge).map_err(str::to_owned);
        assert_eq!(over(&on_edge("rim"), &topology(vec![], edges)), expected, "{case}");
    }

    let seat = |name, middle, area| FaceInfo { area, ..flat_face(name, middle, UP) };
    let none = "the new part has no such face there";
    let faces: [(&str, Vec<FaceInfo>, Result<&str, &str>); 4] = [
        ("another face", vec![seat("top", [0.0, 0.0, 5.0], 77.0)], Ok("top")),
        ("one level higher", vec![seat("top", [0.0, 0.0, 6.0], 1.0)], Err(none)),
        ("of two the one as before", vec![seat("a", [0.0, 0.0, 5.0], 9.0), seat("b", [0.0, 0.0, 5.0], 1.0)], Ok("b")),
        (
            "two of the same size",
            vec![seat("a", [0.0, 0.0, 5.0], 1.0), seat("b", [0.0, 0.0, 5.0], 1.0)],
            Err("the new part has 2 such faces there, and only one can be meant"),
        ),
    ];
    for (case, faces, expected) in faces {
        let expected = expected.map(on_face).map_err(str::to_owned);
        let rim_there = vec![rim("edge", [0.0, 0.0, 5.0], UP, 1.0)];
        assert_eq!(over(&on_face("seat"), &topology(faces, rim_there)), expected, "{case}");
    }
}

#[test]
fn t_joint_07_origins_and_the_joints_of_others_stay_as_they_are() {
    let old = topology(vec![], vec![round_edge("rim", [0.0; 3], UP, 1.5)]);
    let mut fixture = Fixture::new();
    let [base, screw, nut] = std::array::from_fn(|_| fixture.instance(false, Transform::IDENTITY));
    fixture.joint((base, on_face("top")), (screw, FrameRef::Origin), false, JointMotion::Slider { distance: 2.0 });
    let others = fixture.joint((base, on_edge("rim")), (nut, FrameRef::Origin), false, JointMotion::Rigid);
    let lost = fixture.joint((screw, on_edge("gone")), (nut, FrameRef::Origin), false, JointMotion::Rigid);
    let assembly = &fixture.assembly;

    let carried = carry_over(assembly, screw, Some(&old), &old);
    assert_eq!(carried.joints, assembly.joints[..1]);
    assert_eq!(carried.lost, [(lost, "it was broken before".to_owned())]);
    let without_the_old_part = carry_over(assembly, base, None, &old);
    assert_eq!(without_the_old_part.joints, []);
    let both: Vec<_> = without_the_old_part.lost.iter().map(|(joint, reason)| (*joint, &**reason)).collect();
    assert_eq!(both, [(assembly.joints[0].id, "it was broken before"), (others, "it was broken before")]);
    let JointFrame { instance, .. } = &assembly.joints[1].child;
    assert_eq!(*instance, nut);
}

#[test]
fn t_joint_07_what_stands_elsewhere_is_named_with_its_old_place() {
    let [stays, shifted, moves, turns, gone] = std::array::from_fn(|_| InstanceId::new());
    let turned = Transform { rotation: QUARTER_TURN_Z, ..Transform::IDENTITY };
    let before = [stays, shifted, moves, turns, gone].map(|id| (id, moved([1.0, 2.0, 3.0])));
    let after = [
        (stays, moved([1.0, 2.0, 3.0])),
        (shifted, moved([1.0, 2.0, 3.005])),
        (moves, moved([1.0, 2.0, 3.1])),
        (turns, Transform { translation: [1.0, 2.0, 3.0], ..turned }),
    ];
    let mut expected = vec![(moves, moved([1.0, 2.0, 3.0])), (turns, moved([1.0, 2.0, 3.0]))];
    expected.sort_by_key(|(id, _)| *id);
    assert_eq!(displaced(&BTreeMap::from(before), &BTreeMap::from(after)), expected);
}
