mod common;

use std::f64::consts::PI;

use allsmith_assembly_solver::{Places, equal_places, sort_places};
use allsmith_doc_model::{
    FrameRef, Instance, InstanceId, Joint, JointFrame, JointId, JointMotion, Member, PartId, ShapeRef, Transform,
};
use allsmith_kernel_proto::{EdgeInfo, Topology};
use common::{Fixture, QUARTER_TURN_Z, apply, assert_near, flat_face, moved, on_edge, on_face, round_edge, topology};

const UP: [f64; 3] = [0.0, 0.0, 1.0];

/// Four equal holes in a plate 2 mm thick, and round edges that are not like theirs.
fn plate() -> Topology {
    let half = |name, middle| EdgeInfo { length: PI * 1.6, ..round_edge(name, middle, UP, 1.6) };
    let edges = vec![
        round_edge("a", [0.0, 0.0, 2.0], UP, 1.6),
        round_edge("a below", [0.0, 0.0, 0.0], UP, 1.6),
        round_edge("b", [20.0, 0.0, 2.0], UP, 1.6),
        round_edge("b below", [20.0, 0.0, 0.0], UP, 1.6),
        round_edge("c", [20.0, 30.0, 2.005], UP, 1.605),
        round_edge("d", [0.0, 30.0, 2.0], UP, 1.6),
        round_edge("wider", [40.0, 0.0, 2.0], UP, 1.65),
        round_edge("across", [50.0, 0.0, 2.0], [0.0, 1.0, 0.0], 1.6),
        EdgeInfo { length: PI * 0.8, ..round_edge("rounded corner", [60.0, 0.0, 2.0], UP, 1.6) },
        half("first half of e", [80.0, 0.0, 2.0]),
        half("second half of e", [80.0, 0.0, 2.0]),
        half("first half of f", [90.0, 0.0, 2.0]),
        half("second half of f", [90.0, 0.0, 2.0]),
    ];
    topology(vec![flat_face("top", [10.0, 15.0, 2.0], UP)], edges)
}

fn shape(name: &str) -> ShapeRef {
    let FrameRef::Shape { shape } = on_edge(name) else { unreachable!() };
    shape
}

#[test]
fn t_joint_08_equal_places_are_round_alike_and_at_the_same_level() {
    let plate = plate();
    let like = |name: &str| -> Vec<String> {
        equal_places(&shape(name), &plate).unwrap().into_iter().map(|place| place.name).collect()
    };
    assert_eq!(like("a"), ["b", "c", "d"]);
    assert_eq!(like("a below"), ["b below"]);
    assert_eq!(like("wider"), [""; 0]);
    assert_eq!(like("second half of e"), ["first half of f"], "two halves are one place");

    let FrameRef::Shape { shape: flat } = on_face("top") else { unreachable!() };
    assert_eq!(equal_places(&flat, &plate).unwrap_err(), "it is not round");
    assert_eq!(equal_places(&shape("gone"), &plate).unwrap_err(), "the referenced shape no longer exists");
}

/// Two of the plate, the second one turned and somewhere else. A screw is in hole a of the first one, held by its
/// origin and pulled out by 3 mm.
struct Bench {
    fixture: Fixture,
    plates: [InstanceId; 2],
    screw: InstanceId,
    screw_part: Member,
    joint: JointId,
}

impl Bench {
    /// `is_child` tells which side of the joint the screw is.
    fn new(is_child: bool) -> Self {
        let mut fixture = Fixture::new();
        fixture.topology = plate();
        let first = fixture.instance(true, moved([0.0, 0.0, 100.0]));
        let second = fixture.instance(true, Transform { translation: [500.0, 0.0, 0.0], rotation: QUARTER_TURN_Z });
        let screw = fixture.instance(false, Transform::IDENTITY);
        let screw_part = Member::Part(PartId::new());
        fixture.assembly.instances[2].member = screw_part;
        let (plate, own) = ((first, on_edge("a")), (screw, FrameRef::Origin));
        let motion = JointMotion::Slider { distance: 3.0 };
        let joint =
            if is_child { fixture.joint(plate, own, false, motion) } else { fixture.joint(own, plate, false, motion) };
        Self { fixture, plates: [first, second], screw, screw_part, joint }
    }

    fn another_screw(&mut self, placement: Transform) -> InstanceId {
        let id = self.fixture.instance(false, placement);
        self.fixture.assembly.instances.last_mut().unwrap().member = self.screw_part;
        id
    }

    /// The screw is held by its origin, so nobody asks for its shape.
    fn shape_of(&self, member: Member) -> Result<&Topology, String> {
        if member == self.screw_part { Err("the screw has no shape".to_owned()) } else { Ok(&self.fixture.topology) }
    }

    fn sorted(&self, places: &[JointFrame]) -> Places {
        let assembly = &self.fixture.assembly;
        let shape_of = |member| self.shape_of(member);
        let placements = allsmith_assembly_solver::solve(assembly, &shape_of).unwrap().placements;
        let screw = assembly.instances.iter().find(|instance| instance.id == self.screw).unwrap();
        let joint = assembly.joints.iter().find(|joint| joint.id == self.joint).unwrap();
        sort_places(assembly, &placements, (screw, joint), places, &shape_of).unwrap()
    }

    /// Where the solver puts a screw that is really joined there.
    fn solved_at(&self, place: &JointFrame) -> Transform {
        let mut assembly = self.fixture.assembly.clone();
        let id = InstanceId::new();
        let screw = assembly.instances.iter().find(|instance| instance.id == self.screw).unwrap().clone();
        assembly.instances.push(Instance { id, ..screw });
        let mut joint: Joint = assembly.joints.iter().find(|joint| joint.id == self.joint).unwrap().clone();
        let is_child = joint.child.instance == self.screw;
        let (own, other) =
            if is_child { (&mut joint.child, &mut joint.parent) } else { (&mut joint.parent, &mut joint.child) };
        own.instance = id;
        *other = place.clone();
        assembly.joints.push(Joint { id: JointId::new(), ..joint });
        allsmith_assembly_solver::solve(&assembly, &|member| self.shape_of(member)).unwrap().placements[&id]
    }
}

fn at(instance: InstanceId, name: &str) -> JointFrame {
    JointFrame { instance, at: on_edge(name) }
}

#[test]
fn t_joint_08_one_more_stands_like_the_first_at_each_free_place() {
    for is_child in [true, false] {
        let bench = Bench::new(is_child);
        let [first, second] = bench.plates;
        let places = [at(first, "b"), at(first, "d"), at(first, "b"), at(second, "a")];
        let Places { free, taken } = bench.sorted(&places);
        assert_eq!(taken, [], "{is_child}");
        let found: Vec<_> = free.iter().map(|(place, _)| place.clone()).collect();
        assert_eq!(found, [at(first, "b"), at(first, "d"), at(second, "a")], "each place once");
        for (place, placement) in &free {
            let solved = bench.solved_at(place);
            for point in [[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]] {
                assert_near(apply(placement, point), apply(&solved, point), &format!("{is_child} {place:?}"));
            }
        }
        // As the child it is moved along the hole's axis, and as the parent the hole is moved along its own.
        let height = if is_child { 105.0 } else { 99.0 };
        assert_near(apply(&free[0].1, [0.0; 3]), [20.0, 0.0, height], "b");
    }
}

#[test]
fn t_joint_08_a_place_with_the_same_part_is_taken() {
    let mut bench = Bench::new(true);
    let [first, second] = bench.plates;
    // Held at b, but pulled out further. Without a joint in d, turned about its own axis. In c is another part.
    let held = bench.another_screw(Transform::IDENTITY);
    let further = JointMotion::Slider { distance: 9.0 };
    bench.fixture.joint((first, on_edge("b")), (held, FrameRef::Origin), false, further);
    let placed = bench.another_screw(Transform { translation: [0.0, 30.0, 105.0], rotation: QUARTER_TURN_Z });
    let other = bench.fixture.instance(false, moved([20.0, 30.0, 105.005]));
    bench.fixture.assembly.instances.last_mut().unwrap().member = Member::Part(PartId::new());

    let places = [at(first, "a"), at(first, "b"), at(first, "c"), at(first, "d"), at(second, "b")];
    let Places { free, taken } = bench.sorted(&places);
    assert_eq!(taken, [bench.screw, held, placed]);
    let free: Vec<_> = free.into_iter().map(|(place, _)| place).collect();
    assert_eq!(free, [at(first, "c"), at(second, "b")]);
    assert!(!taken.contains(&other));
}

#[test]
fn t_joint_08_a_place_that_cannot_hold_anything_is_refused() {
    let bench = Bench::new(true);
    let assembly = &bench.fixture.assembly;
    let shape_of = |member| bench.shape_of(member);
    let placements = allsmith_assembly_solver::solve(assembly, &shape_of).unwrap().placements;
    let sorted = |place: JointFrame| {
        sort_places(assembly, &placements, (&assembly.instances[2], &assembly.joints[0]), &[place], &shape_of)
    };
    assert_eq!(sorted(at(bench.plates[0], "gone")).unwrap_err(), "the referenced shape no longer exists");
    assert_eq!(sorted(at(InstanceId::new(), "a")).unwrap_err(), "the instance was deleted");
}
