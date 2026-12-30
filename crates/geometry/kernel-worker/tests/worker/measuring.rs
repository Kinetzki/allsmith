//! Distances between parts, faces and edges, parts that come too close to each other, and where bodies balance.

use std::{
    f64::consts::PI,
    time::{Duration, Instant},
};

use allsmith_doc_model::{AxisRef, BodyOperation, FeatureId, FeatureKind, PlaneRef, Point3, ShapeRef, Transform};
use allsmith_kernel_proto::{
    CurveKind, Datum, KernelError, KernelRequest, KernelResponse, Measurement, Near, Overlap, Piece, PlacedState,
    SurfaceKind,
};
use glam::{DQuat, DVec3};

use crate::{
    part::{GROUND, Kernel, Part, near},
    shapes::{CUT, add_block, block, extrude},
};

const NEW: BodyOperation = BodyOperation::NewBody;
const UP: Point3 = [0.0, 0.0, 1.0];
const DOWN: Point3 = [0.0, 0.0, -1.0];

#[test]
fn t_worker_30_every_body_tells_where_it_balances() {
    let kernel = Kernel::default();
    let assert_centers = |part: &Part, expected: &[Point3]| {
        let centers: Vec<Point3> = part.topology().bodies.iter().map(|body| body.center).collect();
        let fits = centers.len() == expected.len() && centers.iter().zip(expected).all(|(a, b)| near(*a, *b));
        assert!(fits, "{centers:?}, expected {expected:?}");
    };

    let mut half_a_ball = Part::on(&kernel);
    let sketch = half_a_ball.sketch(PlaneRef::Xz { offset: 0.0 }, |draw| {
        draw.line([0.0, 0.0], [8.0, 0.0]);
        draw.arc([0.0, 0.0], [8.0, 0.0], [0.0, 8.0]);
        draw.line([0.0, 8.0], [0.0, 0.0]);
    });
    half_a_ball.add(FeatureKind::Revolve { sketch, axis: AxisRef::Z, angle: 360.0, operation: NEW });
    assert_centers(&half_a_ball, &[[0.0, 0.0, 8.0 * 3.0 / 8.0]]);

    let mut drilled = cuboid(&kernel, [10.0, 0.0], [20.0, 20.0], 30.0);
    let hole = drilled.sketch(GROUND, |draw| {
        draw.circle([13.0, 10.0], 2.0);
    });
    drilled.add(extrude(hole, 30.0, CUT));
    let hole = PI * 4.0;
    let drilled_at = (200.0 * 15.0 - hole * 13.0) / (200.0 - hole);
    assert_centers(&drilled, &[[drilled_at, 10.0, 15.0]]);

    let mut wedges = Part::on(&kernel);
    let sketch = wedges.sketch(GROUND, |draw| {
        draw.polygon(&[[10.0, 0.0], [22.0, 0.0], [10.0, 6.0]]);
    });
    let source = wedges.add(extrude(sketch, 5.0, NEW));
    wedges.add(FeatureKind::Mirror { source: vec![source], plane: PlaneRef::Yz { offset: 0.0 } });
    assert_centers(&wedges, &[[14.0, 2.0, 2.5], [-14.0, 2.0, 2.5]]);
}

/// Its middle is the origin.
fn ball(kernel: &Kernel, radius: f64) -> Part {
    let mut part = Part::on(kernel);
    revolve_half_disc(&mut part, radius, NEW);
    part
}

fn revolve_half_disc(part: &mut Part, radius: f64, operation: BodyOperation) {
    let sketch = part.sketch(PlaneRef::Xz { offset: 0.0 }, |draw| {
        draw.arc([0.0, 0.0], [0.0, -radius], [0.0, radius]);
        draw.line([0.0, radius], [0.0, -radius]);
    });
    part.add(FeatureKind::Revolve { sketch, axis: AxisRef::Z, angle: 360.0, operation });
}

/// Stands on the origin.
fn pin(kernel: &Kernel, radius: f64, height: f64) -> Part {
    let mut part = Part::on(kernel);
    let sketch = part.sketch(GROUND, |draw| {
        draw.circle([0.0, 0.0], radius);
    });
    part.add(extrude(sketch, height, NEW));
    part
}

fn cuboid(kernel: &Kernel, from: [f64; 2], to: [f64; 2], height: f64) -> Part {
    let mut part = Part::on(kernel);
    add_block(&mut part, from, to, height, NEW);
    part
}

fn round_wall(part: &Part) -> ShapeRef {
    part.face(|face| matches!(face.surface, SurfaceKind::Cylinder | SurfaceKind::Sphere)).reference
}

fn rim(part: &Part, height: f64) -> ShapeRef {
    part.edge(|edge| edge.curve == CurveKind::Circle && (edge.origin[2] - height).abs() < 1e-6).reference
}

fn whole(part: &Part, at: Point3) -> Piece {
    Piece { item: part.placed("part", at), shape: None }
}

fn only(part: &Part, at: Point3, shape: ShapeRef) -> Piece {
    Piece { item: part.placed("part", at), shape: Some(shape) }
}

fn turned(mut piece: Piece, rotation: DQuat) -> Piece {
    piece.item.transform.rotation = rotation.to_array();
    piece
}

fn try_measure(kernel: &Kernel, first: &Piece, second: &Piece) -> Result<Measurement, KernelError> {
    let answer = kernel.call(KernelRequest::Measure { pieces: Box::new([first.clone(), second.clone()]) });
    answer.map(|answer| match answer {
        KernelResponse::Measured(measurement) => measurement,
        other => panic!("{other:?}"),
    })
}

/// What must come out. `points` only where there is but one place.
#[derive(Default)]
struct Expected {
    distance: f64,
    points: Option<[Point3; 2]>,
    shares_space: bool,
    angle: Option<f64>,
    between: Vec<(Datum, Datum, f64)>,
}

fn check(name: &str, kernel: &Kernel, first: &Piece, second: &Piece, expected: &Expected) {
    let there = |point: Point3| {
        let turn = DQuat::from_axis_angle(DVec3::new(1.0, 2.0, 3.0).normalize(), 0.7);
        turn * DVec3::from_array(point) + DVec3::new(100.0, -50.0, 20.0)
    };
    let elsewhere = |piece: &Piece| {
        let turn = DQuat::from_axis_angle(DVec3::new(1.0, 2.0, 3.0).normalize(), 0.7);
        let Transform { translation, rotation } = piece.item.transform;
        let transform = Transform {
            translation: there(translation).to_array(),
            rotation: (turn * DQuat::from_array(rotation)).to_array(),
        };
        Piece { item: PlacedState { transform, ..piece.item.clone() }, shape: piece.shape.clone() }
    };
    let close = |a: f64, b: f64| (a - b).abs() < 1e-6;
    let look = |what: &str, first: &Piece, second: &Piece, is_turned: bool, place: &dyn Fn(Point3) -> DVec3| {
        let found = try_measure(kernel, first, second).unwrap_or_else(|error| panic!("{name}, {what}: {error}"));
        assert!(close(found.distance, expected.distance), "{name}, {what}: {found:?}");
        assert_eq!(found.shares_space, expected.shares_space, "{name}, {what}: {found:?}");
        assert_eq!(found.points.is_none(), expected.shares_space, "{name}, {what}: {found:?}");
        let points = found.points.map(|points| points.map(DVec3::from_array));
        if let Some([a, b]) = points {
            assert!(close(a.distance(b), expected.distance), "{name}, {what}: {found:?}");
        }
        if let (Some(points), Some(mut wanted)) = (points, expected.points) {
            if is_turned {
                wanted.reverse();
            }
            let is_there = points.iter().zip(wanted).all(|(point, wanted)| point.distance(place(wanted)) < 1e-5);
            assert!(is_there, "{name}, {what}: {found:?}");
        }
        let is_same_angle = match (found.angle, expected.angle) {
            (Some(found), Some(expected)) => close(found, expected),
            (found, expected) => found.is_none() && expected.is_none(),
        };
        assert!(is_same_angle, "{name}, {what}: {found:?}");
        let between = expected
            .between
            .iter()
            .map(|&(a, b, distance)| if is_turned { (b, a, distance) } else { (a, b, distance) });
        let alike = found.between.iter().zip(between.clone());
        let alike = alike
            .filter(|(found, (a, b, distance))| (found.from, found.to) == (*a, *b) && close(found.distance, *distance));
        assert_eq!([found.between.len(), alike.count()], [between.len(); 2], "{name}, {what}: {found:?}");
    };
    look("as it stands", first, second, false, &DVec3::from_array);
    look("the other way round", second, first, true, &DVec3::from_array);
    look("elsewhere", &elsewhere(first), &elsewhere(second), false, &there);
}

#[test]
fn t_worker_32_parts_are_as_far_apart_as_their_surfaces() {
    let kernel = Kernel::default();
    let (large, small) = (ball(&kernel, 10.0), ball(&kernel, 5.0));
    let (thick, thin) = (pin(&kernel, 5.0, 10.0), pin(&kernel, 3.0, 10.0));
    let block = cuboid(&kernel, [0.0, 0.0], [10.0, 20.0], 30.0);
    let cube = cuboid(&kernel, [-1.0, -1.0], [1.0, 1.0], 2.0);
    let origin = [0.0; 3];
    let apart = |distance: f64| Expected { distance, ..Expected::default() };
    let at = |distance: f64, points: [Point3; 2]| Expected { points: Some(points), ..apart(distance) };
    let shared = || Expected { shares_space: true, ..Expected::default() };
    for (name, first, second, expected) in [
        (
            "two balls",
            whole(&large, origin),
            whole(&small, [12.0, 16.0, 0.0]),
            at(5.0, [[6.0, 8.0, 0.0], [9.0, 12.0, 0.0]]),
        ),
        ("parallel cylinders", whole(&thick, origin), whole(&thin, [12.0, 0.0, 0.0]), apart(4.0)),
        (
            "two corners",
            whole(&block, origin),
            whole(&block, [13.0, 24.0, 42.0]),
            at(13.0, [[10.0, 20.0, 30.0], [13.0, 24.0, 42.0]]),
        ),
        ("two edges", whole(&block, origin), whole(&block, [13.0, 24.0, 0.0]), apart(5.0)),
        (
            "hardly any space",
            whole(&large, origin),
            whole(&block, [10.02, -10.0, -15.0]),
            at(0.02, [[10.0, 0.0, 0.0], [10.02, 0.0, 0.0]]),
        ),
        ("touching at a face", whole(&block, origin), whole(&block, [10.0, 0.0, 0.0]), apart(0.0)),
        (
            "touching at a corner",
            whole(&block, origin),
            whole(&block, [10.0, 20.0, 30.0]),
            at(0.0, [[10.0, 20.0, 30.0]; 2]),
        ),
        ("touching at a point", whole(&large, origin), whole(&small, [0.0, 15.0, 0.0]), at(0.0, [[0.0, 10.0, 0.0]; 2])),
        ("one in the other", whole(&block, origin), whole(&cube, [5.0, 5.0, 5.0]), shared()),
        ("overlapping", whole(&block, origin), whole(&cube, [10.5, 5.0, 5.0]), shared()),
    ] {
        check(name, &kernel, &first, &second, &expected);
    }
}

/// The surfaces run alongside each other, so they are equally close at more than one place.
#[test]
fn t_worker_32_what_lies_in_a_hole_is_as_far_from_its_wall_as_there_is_play() {
    let kernel = Kernel::default();
    let mut plate = cuboid(&kernel, [-20.0, -20.0], [20.0, 20.0], 10.0);
    let sketch = plate.sketch(GROUND, |draw| {
        draw.circle([0.0, 0.0], 5.3);
    });
    plate.add(extrude(sketch, 10.0, CUT));
    let mut cup = cuboid(&kernel, [-20.0, -20.0], [20.0, 20.0], 20.0);
    revolve_half_disc(&mut cup, 5.3, CUT);
    let (bolt, ball) = (pin(&kernel, 5.0, 10.0), ball(&kernel, 5.0));
    let apart = |distance: f64| Expected { distance, ..Expected::default() };
    let origin = [0.0; 3];
    check("a pin in the middle", &kernel, &whole(&plate, origin), &whole(&bolt, origin), &apart(0.3));
    check("a pin to one side", &kernel, &whole(&plate, origin), &whole(&bolt, [0.12, 0.16, 0.0]), &apart(0.1));
    check("a ball in the middle", &kernel, &whole(&cup, origin), &whole(&ball, origin), &apart(0.3));
    let walls = [only(&plate, origin, round_wall(&plate)), only(&bolt, [0.12, 0.16, 2.0], round_wall(&bolt))];
    let expected = Expected { angle: Some(0.0), between: vec![(Datum::Axis, Datum::Axis, 0.2)], ..apart(0.1) };
    check("the walls of both", &kernel, &walls[0], &walls[1], &expected);
}

#[test]
fn t_worker_32_faces_and_edges_also_tell_how_their_axes_centres_and_planes_lie() {
    use Datum::{Axis, Center, Line, Plane};
    let kernel = Kernel::default();
    let (large, small) = (ball(&kernel, 10.0), ball(&kernel, 5.0));
    let (thick, thin) = (pin(&kernel, 5.0, 40.0), pin(&kernel, 3.0, 40.0));
    let block = cuboid(&kernel, [0.0, 0.0], [10.0, 20.0], 30.0);
    let origin = [0.0; 3];
    let (top, bottom) = (block.face_facing(UP), block.face_facing(DOWN));
    let (floor, upright) = (block.edge_at([5.0, 0.0, 0.0]), block.edge_at([0.0, 0.0, 15.0]));
    let expect = |distance: f64, points: Option<[Point3; 2]>, angle: Option<f64>, between: Vec<(Datum, Datum, f64)>| {
        Expected { distance, points, shares_space: false, angle, between }
    };
    let lying = DQuat::from_rotation_y(std::f64::consts::FRAC_PI_2);
    let slanted = DQuat::from_rotation_y(-std::f64::consts::FRAC_PI_6);
    for (name, first, second, expected) in [
        (
            "two balls",
            only(&large, origin, round_wall(&large)),
            only(&small, [12.0, 16.0, 0.0], round_wall(&small)),
            expect(5.0, Some([[6.0, 8.0, 0.0], [9.0, 12.0, 0.0]]), None, vec![(Center, Center, 20.0)]),
        ),
        (
            "parallel cylinders",
            only(&thick, origin, round_wall(&thick)),
            only(&thin, [12.0, 0.0, 0.0], round_wall(&thin)),
            expect(4.0, None, Some(0.0), vec![(Axis, Axis, 12.0)]),
        ),
        (
            "crossed cylinders",
            only(&thick, [0.0, 0.0, -20.0], round_wall(&thick)),
            turned(only(&thin, [-20.0, 12.0, 0.0], round_wall(&thin)), lying),
            expect(4.0, Some([[0.0, 5.0, 0.0], [0.0, 9.0, 0.0]]), Some(90.0), vec![(Axis, Axis, 12.0)]),
        ),
        (
            "faces that face each other",
            only(&block, origin, top.clone()),
            only(&block, [3.0, 4.0, 37.0], bottom.clone()),
            expect(7.0, None, Some(0.0), vec![(Plane, Plane, 7.0)]),
        ),
        (
            "parallel faces side by side",
            only(&block, origin, top.clone()),
            only(&block, [40.0, 0.0, 40.0], bottom.clone()),
            expect(1000.0_f64.sqrt(), None, Some(0.0), vec![(Plane, Plane, 10.0)]),
        ),
        (
            "slanted faces",
            only(&block, origin, top.clone()),
            turned(only(&block, [2.0, 0.0, 34.0], bottom), slanted),
            expect(4.0, None, Some(30.0), vec![]),
        ),
        (
            "an edge along a face",
            only(&block, origin, top.clone()),
            only(&block, [0.0, 5.0, 35.0], floor.clone()),
            expect(5.0, None, Some(0.0), vec![(Plane, Line, 5.0)]),
        ),
        (
            "an edge that points at a face",
            only(&block, origin, top.clone()),
            only(&block, [5.0, 5.0, 31.0], upright.clone()),
            expect(1.0, Some([[5.0, 5.0, 30.0], [5.0, 5.0, 31.0]]), Some(90.0), vec![]),
        ),
        (
            "crossed edges",
            only(&block, origin, floor),
            only(&block, [5.0, 0.0, 3.0], upright),
            expect(3.0, Some([[5.0, 0.0, 0.0], [5.0, 0.0, 3.0]]), Some(90.0), vec![]),
        ),
        (
            "round edges",
            only(&thick, origin, rim(&thick, 40.0)),
            only(&thin, [12.0, 0.0, 5.0], rim(&thin, 40.0)),
            expect(
                41.0_f64.sqrt(),
                Some([[5.0, 0.0, 40.0], [9.0, 0.0, 45.0]]),
                Some(0.0),
                vec![(Center, Center, 13.0), (Axis, Axis, 12.0)],
            ),
        ),
        (
            "a ball above a face",
            only(&block, origin, top),
            only(&small, [5.0, 10.0, 42.0], round_wall(&small)),
            expect(7.0, Some([[5.0, 10.0, 30.0], [5.0, 10.0, 37.0]]), None, vec![(Plane, Center, 12.0)]),
        ),
        (
            "a face and a whole part",
            only(&large, origin, round_wall(&large)),
            whole(&block, [14.0, -10.0, -15.0]),
            expect(4.0, Some([[10.0, 0.0, 0.0], [14.0, 0.0, 0.0]]), None, vec![]),
        ),
    ] {
        check(name, &kernel, &first, &second, &expected);
    }
}

#[test]
fn t_worker_32_a_face_or_edge_that_goes_through_a_part_or_lies_in_it_has_no_distance() {
    let kernel = Kernel::default();
    let block = cuboid(&kernel, [0.0, 0.0], [10.0, 20.0], 30.0);
    let cube = cuboid(&kernel, [-1.0, -1.0], [1.0, 1.0], 2.0);
    let plate = cuboid(&kernel, [-40.0, -40.0], [40.0, 40.0], 1.0);
    let through = [5.0, 5.0, 12.0];
    for (name, first, second, angle) in [
        ("a face inside", whole(&block, [0.0; 3]), only(&cube, through, cube.face_facing(UP)), None),
        ("an edge inside", whole(&block, [0.0; 3]), only(&cube, through, cube.edge_at([1.0, 0.0, 0.0])), None),
        ("a face right through", whole(&block, [0.0; 3]), only(&plate, through, plate.face_facing(UP)), None),
        (
            "a face through a face",
            only(&block, [0.0; 3], block.face_facing([1.0, 0.0, 0.0])),
            only(&plate, through, plate.face_facing(UP)),
            Some(90.0),
        ),
    ] {
        check(name, &kernel, &first, &second, &Expected { angle, ..Expected::default() });
    }
}

#[test]
fn t_worker_32_what_cannot_be_measured_is_refused() {
    let kernel = Kernel::default();
    let block = cuboid(&kernel, [0.0, 0.0], [10.0, 20.0], 30.0);
    let mut sketched = Part::on(&kernel);
    sketched.sketch(GROUND, |draw| {
        draw.rectangle([0.0, 0.0], [5.0, 5.0]);
    });
    let here = whole(&block, [0.0; 3]);
    let refused = try_measure(&kernel, &here, &whole(&sketched, [0.0; 3]));
    assert!(matches!(&refused, Err(KernelError::Rejected { reason }) if reason.contains("no body")), "{refused:?}");
    let gone = ShapeRef { name: format!("{}/side/1", FeatureId::new()), ..block.face_facing(UP) };
    let refused = try_measure(&kernel, &only(&block, [0.0; 3], gone.clone()), &here);
    assert_eq!(refused, Err(KernelError::RefLost { reference: gone }));
}

/// Two plates with 500 holes each, 3 mm apart, whose holes do not meet.
#[test]
#[ignore = "slow"]
fn t_worker_32_bodies_with_500_faces_are_measured_within_a_second() {
    let kernel = Kernel::default();
    let mut plate = Part::on(&kernel);
    let sketch = plate.sketch(GROUND, |draw| {
        draw.rectangle([0.0, 0.0], [100.0, 80.0]);
        for hole in 0..500 {
            draw.circle([2.0 + f64::from(hole % 25) * 4.0, 2.0 + f64::from(hole / 25) * 4.0], 1.0);
        }
    });
    plate.add(extrude(sketch, 5.0, NEW));
    assert!(plate.topology().bodies[0].faces.len() > 500);
    let (lower, upper) = (whole(&plate, [0.0; 3]), whole(&plate, [0.7, 0.9, 8.0]));
    for (name, first, second) in [
        ("parts", &lower, &upper),
        (
            "faces",
            &only(&plate, [0.0; 3], plate.face_facing(UP)),
            &only(&plate, [0.7, 0.9, 8.0], plate.face_facing(DOWN)),
        ),
    ] {
        let start = Instant::now();
        let found = try_measure(&kernel, first, second).unwrap();
        let taken = start.elapsed();
        println!("{name}: {taken:?}");
        assert!((found.distance - 3.0).abs() < 1e-6, "{name}: {found:?}");
        assert!(taken < Duration::from_secs(1), "{name} took {taken:?}");
    }
}

fn looked_at(kernel: &Kernel, items: &[PlacedState], gap: f64) -> Result<(Vec<Overlap>, Vec<Near>), KernelError> {
    let groups = (0..items.len() as u32).collect();
    let answer = kernel.call(KernelRequest::Interference { items: items.to_vec(), groups, gap, from: 0 });
    answer.map(|answer| match answer {
        KernelResponse::Overlaps { found, near, next: None } => (found, near),
        other => panic!("{other:?}"),
    })
}

/// Blocks of 10 x 20 x 30 mm in a row: the second touches the first, 0.3 and 0.6 mm follow, and the last stands in the
/// one before.
#[test]
fn t_worker_33_parts_that_are_too_close_are_listed_with_where() {
    let (part, _) = block();
    let row = [0.0, 10.0, 20.3, 30.9, 35.9].map(|x| part.placed("block", [x, 0.0, 0.0]));
    let look = |gap: f64| looked_at(&part.kernel, &row, gap).unwrap();
    let pairs = |near: &[Near]| near.iter().map(|near| (near.a, near.b)).collect::<Vec<_>>();

    let (today, none) = look(0.0);
    assert_eq!(today.iter().map(|overlap| (overlap.a, overlap.b)).collect::<Vec<_>>(), [(3, 4)]);
    assert_eq!(none, []);

    let (overlaps, near) = look(0.5);
    assert_eq!((overlaps, pairs(&near)), (today.clone(), vec![(1, 2)]));
    let [on_first, on_second] = near[0].points;
    assert!((near[0].distance - 0.3).abs() < 1e-9, "{near:?}");
    assert!((on_first[0] - 20.0).abs() < 1e-9 && (on_second[0] - 20.3).abs() < 1e-9, "{near:?}");
    assert!((1..3).all(|axis| (on_first[axis] - on_second[axis]).abs() < 1e-9), "{near:?}");

    for (gap, expected) in [(0.3, vec![]), (0.3001, vec![(1, 2)]), (0.6001, vec![(1, 2), (2, 3)])] {
        let (overlaps, near) = look(gap);
        assert_eq!((overlaps, pairs(&near)), (today.clone(), expected), "closer than {gap}");
    }
    for gap in [-0.1, f64::NAN, f64::INFINITY] {
        let refused = looked_at(&part.kernel, &row, gap);
        assert!(matches!(refused, Err(KernelError::Rejected { .. })), "{gap}: {refused:?}");
    }
}

/// Every wheel is closer than 0.5 mm to those beside it, but not to those across.
#[test]
#[ignore = "slow"]
fn t_worker_33_a_hundred_parts_are_looked_at_in_one_go() {
    let kernel = Kernel::default();
    let wheels = [0, 1, 2, 3, 4].map(|step| pin(&kernel, 10.0 - 0.01 * f64::from(step), 5.0 + f64::from(step)));
    let place = |index: u32| [20.2 * f64::from(index % 10), 20.2 * f64::from(index / 10), 0.0];
    let items: Vec<PlacedState> =
        (0..100).map(|index| wheels[index as usize % 5].placed("wheel", place(index))).collect();
    let start = Instant::now();
    let (overlaps, near) = looked_at(&kernel, &items, 0.5).unwrap();
    println!("100 parts: {:?}", start.elapsed());
    assert_eq!((overlaps, near.len()), (vec![], 180));
    let radius = |index: u32| 10.0 - 0.01 * f64::from(index % 5);
    for Near { a, b, distance, .. } in near {
        let expected = 20.2 - radius(a) - radius(b);
        assert!((distance - expected).abs() < 1e-6, "{a} and {b}: {distance}, expected {expected}");
    }
}
