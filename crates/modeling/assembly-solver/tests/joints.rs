mod common;

use allsmith_assembly_solver::axis;
use allsmith_doc_model::{FrameRef, JointMotion, Member, PartId, Point3, Transform};
use common::{Fixture, QUARTER_TURN_Z, apply, assert_near, moved, on_edge, on_face};

#[test]
fn t_joint_01_frames_align_as_the_motion_requires() {
    // The parent stands at x = 100, turned a quarter, so its X axis is the world's Y axis. The
    // child's bottom meets the parent's top. Expected: where the child's origin and the point
    // [1, 0, 2] on it end up.
    let cases: [(&str, JointMotion, Point3, Point3); 7] = [
        ("rigid", JointMotion::Rigid, [100.0, 0.0, 10.0], [100.0, 1.0, 12.0]),
        ("revolute", JointMotion::Revolute { angle: 90.0 }, [100.0, 0.0, 10.0], [99.0, 0.0, 12.0]),
        ("revolute back", JointMotion::Revolute { angle: -90.0 }, [100.0, 0.0, 10.0], [101.0, 0.0, 12.0]),
        ("slider", JointMotion::Slider { distance: 5.0 }, [100.0, 0.0, 15.0], [100.0, 1.0, 17.0]),
        ("slider back", JointMotion::Slider { distance: -5.0 }, [100.0, 0.0, 5.0], [100.0, 1.0, 7.0]),
        (
            "cylindrical",
            JointMotion::Cylindrical { angle: 180.0, distance: 2.0 },
            [100.0, 0.0, 12.0],
            [100.0, -1.0, 14.0],
        ),
        ("planar", JointMotion::Planar { x: 3.0, y: 4.0, angle: 90.0 }, [96.0, 3.0, 10.0], [95.0, 3.0, 12.0]),
    ];
    for (name, motion, origin, point) in cases {
        let mut fixture = Fixture::new();
        let placement = Transform { translation: [100.0, 0.0, 0.0], rotation: QUARTER_TURN_Z };
        let parent = fixture.instance(true, placement);
        let child = fixture.instance(false, moved([7.0, 7.0, 7.0]));
        fixture.joint((parent, on_face("top")), (child, on_face("bottom")), true, motion);
        let solved = fixture.solve().unwrap();
        assert_eq!(solved.broken_joints.len(), 0, "{name}");
        assert_eq!(solved.placements[&parent], placement, "{name}");
        assert_near(apply(&solved.placements[&child], [0.0; 3]), origin, name);
        assert_near(apply(&solved.placements[&child], [1.0, 0.0, 2.0]), point, name);
    }
}

#[test]
fn t_joint_01_faces_that_look_at_each_other_meet_without_turning_a_part() {
    let directions = [
        [1.0, 0.0, 0.0],
        [-1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, -1.0, 0.0],
        [0.0, 0.0, 1.0],
        [0.0, 0.0, -1.0],
        [0.6, 0.0, 0.8],
        [-0.48, 0.6, -0.64],
    ];
    for direction in directions {
        let mut fixture = Fixture::new();
        fixture.plane("here", [1.0, 2.0, 3.0], direction);
        fixture.plane("there", [-4.0, 5.0, 6.0], direction.map(|part: f64| -part));
        let parent = fixture.instance(true, Transform::IDENTITY);
        let child = fixture.instance(false, moved([7.0, 7.0, 7.0]));
        fixture.joint((parent, on_face("here")), (child, on_face("there")), true, JointMotion::Rigid);
        let placed = &fixture.solve().unwrap().placements[&child];
        let what = format!("{direction:?}");
        for point in [[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] {
            assert_near(apply(placed, point), [point[0] + 5.0, point[1] - 3.0, point[2] - 3.0], &what);
        }
    }
}

#[test]
fn t_joint_01_axes_of_round_faces_and_edges_align() {
    let mut fixture = Fixture::new();
    let parent = fixture.instance(true, Transform::IDENTITY);
    let pin = fixture.instance(false, Transform::IDENTITY);
    let cap = fixture.instance(false, Transform::IDENTITY);
    // The hole's frame has Z along +Y and X along +Z. Unflipped, a part's own origin takes on
    // those axes.
    fixture.joint((parent, on_face("hole")), (pin, FrameRef::Origin), false, JointMotion::Slider { distance: 3.0 });
    fixture.joint((parent, on_edge("rim")), (cap, on_face("top")), false, JointMotion::Rigid);
    let solved = fixture.solve().unwrap();
    let pin = &solved.placements[&pin];
    assert_near(apply(pin, [0.0; 3]), [5.0, 3.0, 5.0], "pin origin");
    assert_near(apply(pin, [0.0, 0.0, 1.0]), [5.0, 4.0, 5.0], "pin Z");
    assert_near(apply(pin, [1.0, 0.0, 0.0]), [5.0, 3.0, 6.0], "pin X");
    let cap = &solved.placements[&cap];
    assert_near(apply(cap, [0.0, 0.0, 10.0]), [5.0, 10.0, 5.0], "cap top");
    assert_near(apply(cap, [0.0; 3]), [5.0, 0.0, 5.0], "cap origin");
}

#[test]
fn t_joint_02_loops_are_refused_with_their_joints() {
    let mut fixture = Fixture::new();
    let own = fixture.instance(true, Transform::IDENTITY);
    let itself = fixture.joint((own, FrameRef::Origin), (own, on_face("top")), false, JointMotion::Rigid);
    assert_eq!(fixture.solve().unwrap_err().joints, [itself], "self-joint");

    let mut fixture = Fixture::new();
    let [a, b, c, outside] = std::array::from_fn(|_| fixture.instance(false, Transform::IDENTITY));
    let mut join =
        |parent, child| fixture.joint((parent, FrameRef::Origin), (child, FrameRef::Origin), false, JointMotion::Rigid);
    join(a, outside);
    // The ring counts although the joints do not all point the same way around it.
    let ring = [join(a, b), join(c, b), join(a, c)];
    let mut found = fixture.solve().unwrap_err().joints;
    found.sort();
    let mut expected = ring.to_vec();
    expected.sort();
    assert_eq!(found, expected, "three-part ring");

    let mut fixture = Fixture::new();
    let [a, b] = std::array::from_fn(|_| fixture.instance(false, Transform::IDENTITY));
    let first = fixture.joint((a, FrameRef::Origin), (b, FrameRef::Origin), false, JointMotion::Rigid);
    let second = fixture.joint((a, on_face("lost")), (b, FrameRef::Origin), false, JointMotion::Rigid);
    assert_eq!(fixture.solve().unwrap_err().joints, [first, second], "second joint on a pair");
}

#[test]
fn t_joint_03_children_follow_a_changed_joint_value() {
    let tip = |angle| {
        let mut fixture = Fixture::new();
        let base = fixture.instance(true, Transform::IDENTITY);
        let arm = fixture.instance(false, Transform::IDENTITY);
        let hand = fixture.instance(false, Transform::IDENTITY);
        // Listed from the far end, because the order of joints must not matter.
        let out = JointMotion::Planar { x: 50.0, y: 0.0, angle: 0.0 };
        fixture.joint((arm, FrameRef::Origin), (hand, FrameRef::Origin), false, out);
        fixture.joint((base, FrameRef::Origin), (arm, FrameRef::Origin), false, JointMotion::Revolute { angle });
        apply(&fixture.solve().unwrap().placements[&hand], [1.0, 0.0, 0.0])
    };
    assert_near(tip(0.0), [51.0, 0.0, 0.0], "0");
    assert_near(tip(90.0), [0.0, 51.0, 0.0], "90");
    assert_near(tip(-180.0), [-51.0, 0.0, 0.0], "-180");
    assert_near(tip(360.0 * 1000.0 + 90.0), [0.0, 51.0, 0.0], "a thousand turns and 90");
}

#[test]
fn t_joint_04_a_broken_joint_leaves_the_rest_solved() {
    let cases = [
        ("lost", on_face("gone"), "parent side: the referenced shape no longer exists"),
        ("ambiguous", on_face("twin"), "parent side: the reference now matches several shapes"),
        ("sphere", on_face("ball"), "parent side: the face has no axis or normal to align with"),
        ("spline", on_edge("spline"), "parent side: the edge is neither straight nor round"),
        ("no direction", on_face("flat"), "parent side: the shape has no clear direction"),
    ];
    for (name, at, reason) in cases {
        let mut fixture = Fixture::new();
        let base = fixture.instance(true, Transform::IDENTITY);
        let own_place = moved([30.0, 0.0, 0.0]);
        let loose = fixture.instance(false, own_place);
        let follower = fixture.instance(false, Transform::IDENTITY);
        let other = fixture.instance(false, Transform::IDENTITY);
        let broken = fixture.joint((base, at), (loose, on_face("bottom")), true, JointMotion::Rigid);
        fixture.joint((loose, on_face("top")), (follower, on_face("bottom")), true, JointMotion::Rigid);
        fixture.joint((base, on_face("top")), (other, on_face("bottom")), true, JointMotion::Rigid);
        let solved = fixture.solve().unwrap();
        assert_eq!(solved.broken_joints.into_iter().collect::<Vec<_>>(), [(broken, reason.to_owned())], "{name}");
        assert_eq!(solved.placements[&loose], own_place, "{name}");
        assert_near(apply(&solved.placements[&follower], [0.0; 3]), [30.0, 0.0, 10.0], name);
        assert_near(apply(&solved.placements[&other], [0.0; 3]), [0.0, 0.0, 10.0], name);
    }
}

#[test]
fn t_joint_04_a_deleted_part_breaks_only_joints_on_its_shapes() {
    let mut fixture = Fixture::new();
    let base = fixture.instance(true, Transform::IDENTITY);
    let ghost = fixture.instance(false, moved([5.0, 0.0, 0.0]));
    let broken = fixture.joint((base, on_face("top")), (ghost, on_face("bottom")), true, JointMotion::Rigid);
    fixture.assembly.instances[1].member = Member::Part(PartId::new());
    let solved = fixture.solve().unwrap();
    assert_eq!(solved.broken_joints[&broken], "child side: the part was deleted");
    assert_eq!(solved.placements[&ghost], moved([5.0, 0.0, 0.0]));
}

#[test]
fn t_joint_06_the_axis_of_a_joint_is_the_direction_along_which_its_sides_meet() {
    let fixture = Fixture::new();
    let cases = [
        ("a flat face", on_face("bottom"), Some([0.0, 0.0, -1.0])),
        ("a round face", on_face("hole"), Some([0.0, 1.0, 0.0])),
        ("a straight edge", on_edge("side"), Some([1.0, 0.0, 0.0])),
        ("a round edge", on_edge("rim"), Some([0.0, 1.0, 0.0])),
        ("the origin", FrameRef::Origin, Some([0.0, 0.0, 1.0])),
        ("a face that is gone", on_face("gone"), None),
        ("an edge that is gone", on_edge("gone"), None),
        ("one of two faces with this name", on_face("twin"), None),
        ("a ball", on_face("ball"), None),
        ("a curve", on_edge("spline"), None),
    ];
    for (case, at, expected) in cases {
        match (axis(&at, || Ok(&fixture.topology)), expected) {
            (Some(found), Some(expected)) => assert_near(found, expected, case),
            (found, expected) => assert_eq!(found, expected, "{case}"),
        }
    }
    assert_eq!(axis(&on_face("top"), || Err("the part was deleted".to_owned())), None);
}

#[test]
fn a_grounded_child_pulls_its_parent_along() {
    let mut fixture = Fixture::new();
    let parent = fixture.instance(false, moved([999.0; 3]));
    let child = fixture.instance(true, moved([0.0, 0.0, 50.0]));
    fixture.joint((parent, on_face("top")), (child, on_face("bottom")), true, JointMotion::Slider { distance: 1.0 });
    let solved = fixture.solve().unwrap();
    assert_near(apply(&solved.placements[&parent], [0.0; 3]), [0.0, 0.0, 39.0], "parent");
    assert_eq!(solved.placements[&child], moved([0.0, 0.0, 50.0]));
}

#[test]
fn a_joint_between_two_grounded_instances_is_reported() {
    let mut fixture = Fixture::new();
    let a = fixture.instance(true, Transform::IDENTITY);
    let b = fixture.instance(true, moved([1.0, 0.0, 0.0]));
    let joint = fixture.joint((a, FrameRef::Origin), (b, FrameRef::Origin), false, JointMotion::Rigid);
    let solved = fixture.solve().unwrap();
    assert_eq!(solved.broken_joints[&joint], "both of its parts are already held in place");
    assert_eq!(solved.placements[&b], moved([1.0, 0.0, 0.0]));
}

#[test]
fn without_a_grounded_instance_the_topmost_parent_stays() {
    let mut fixture = Fixture::new();
    let child = fixture.instance(false, Transform::IDENTITY);
    let parent = fixture.instance(false, moved([20.0, 0.0, 0.0]));
    let alone = fixture.instance(false, moved([0.0, 9.0, 0.0]));
    fixture.joint((parent, on_face("top")), (child, on_face("bottom")), true, JointMotion::Rigid);
    let solved = fixture.solve().unwrap();
    assert_eq!(solved.placements[&parent], moved([20.0, 0.0, 0.0]));
    assert_near(apply(&solved.placements[&child], [0.0; 3]), [20.0, 0.0, 10.0], "child");
    assert_eq!(solved.placements[&alone], moved([0.0, 9.0, 0.0]));
}
