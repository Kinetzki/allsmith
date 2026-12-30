//! The quick look must find every pair of bodies that shares volume, and it must not matter in
//! how many portions parts are compared.

use std::f64::consts::PI;

use allsmith_doc_model::{BodyId, FeatureId};
use allsmith_occt_bridge::{Frame, Loop, Region, Segment, SegmentKind, Shape, extrude, profile, revolve};

use super::*;
use crate::state::Body;

const FLOOR: Frame = Frame { origin: [0.0; 3], x_direction: [1.0, 0.0, 0.0], normal: [0.0, 0.0, 1.0] };
/// Its y is the world's z.
const WALL: Frame = Frame { origin: [0.0; 3], x_direction: [1.0, 0.0, 0.0], normal: [0.0, -1.0, 0.0] };

const RADIUS: f64 = 10.0;
const HEIGHT: f64 = 5.0;
/// Less than the triangles of a round body stray from its surface.
const DEPTH: f64 = 0.02;

fn line(start: [f64; 2], end: [f64; 2]) -> Segment {
    Segment { kind: SegmentKind::Line, start, end, center: [0.0; 2], radius: 0.0, clockwise: false }
}

/// Bounded by straight lines from corner to corner.
fn polygon(corners: &[[f64; 2]]) -> Loop {
    let ends = corners.iter().zip(corners.iter().cycle().skip(1));
    Loop { segments: ends.map(|(start, end)| line(*start, *end)).collect() }
}

fn circle(radius: f64, clockwise: bool) -> Loop {
    let start = [radius, 0.0];
    Loop {
        segments: vec![Segment { kind: SegmentKind::Circle, start, end: start, center: [0.0; 2], radius, clockwise }],
    }
}

fn upright(loops: Vec<Loop>, height: f64) -> Shape {
    let outline = profile(&FLOOR, &[Region { loops }]).unwrap().shape;
    extrude(&outline, [0.0, 0.0, height]).unwrap().shape
}

/// Its middle is the origin.
fn cube(side: f64) -> Shape {
    let half = side / 2.0;
    let bottom = polygon(&[[-half, -half], [half, -half], [half, half], [-half, half]]);
    moved(&upright(vec![bottom], side), DVec3::new(0.0, 0.0, -half))
}

fn cylinder(radius: f64) -> Shape {
    upright(vec![circle(radius, false)], HEIGHT)
}

fn ring(outside: f64, inside: f64) -> Shape {
    upright(vec![circle(outside, false), circle(inside, true)], HEIGHT)
}

fn ball(radius: f64) -> Shape {
    let (bottom, top) = ([0.0, -radius], [0.0, radius]);
    let round = Segment { kind: SegmentKind::Arc, radius, ..line(bottom, top) };
    let half = Region { loops: vec![Loop { segments: vec![round, line(top, bottom)] }] };
    revolve(&profile(&WALL, &[half]).unwrap().shape, [0.0; 3], [0.0, 0.0, 1.0], 360.0).unwrap().shape
}

fn without(shape: &Shape, tool: &Shape) -> Shape {
    boolean(shape, std::slice::from_ref(tool), BooleanKind::Cut).unwrap().unwrap().shape
}

fn moved(shape: &Shape, by: DVec3) -> Shape {
    transformed(shape, &rows(&DAffine3::from_translation(by))).unwrap().shape
}

fn part(shapes: Vec<Shape>) -> Rc<PartState> {
    let feature = FeatureId::new();
    let mut state = PartState::default();
    state.bodies = (0..).zip(shapes).map(|(index, shape)| Body::from_file(BodyId { feature, index }, shape)).collect();
    Rc::new(state)
}

fn placed(state: &Rc<PartState>, placement: DAffine3) -> PlacedPart {
    PlacedPart { name: "part".into(), state: state.clone(), placement }
}

/// What a cylinder of the given radius loses to a plane that cuts it `depth` below its surface.
fn slice(radius: f64, depth: f64) -> f64 {
    let rest = radius - depth;
    (radius * radius * (rest / radius).acos() - rest * (radius * radius - rest * rest).sqrt()) * HEIGHT
}

/// Compares every body of one part with every body of the other.
fn thorough(first: &PlacedPart, second: &PlacedPart) -> f64 {
    let bodies = |part: &PlacedPart| 0..part.state.bodies.len() as u32;
    let every = bodies(first).flat_map(|a| bodies(second).map(move |b| BodyPair { first: a, second: b }));
    let placement = Meeting::of(first, second).placement();
    shared_volume(&first.state, &second.state, &placement, &every.collect::<Vec<_>>()).unwrap()
}

fn check(name: &str, first: &Rc<PartState>, second: &Rc<PartState>, placement: DAffine3, expected: f64) {
    // Where both stand must not matter.
    let anywhere = DAffine3::from_rotation_translation(
        DQuat::from_axis_angle(DVec3::new(1.0, 2.0, 3.0).normalize(), 0.7),
        DVec3::new(100.0, -50.0, 20.0),
    );
    let pair = (placed(first, anywhere), placed(second, anywhere * placement));
    for (a, b) in [(&pair.0, &pair.1), (&pair.1, &pair.0)] {
        let shared = match relation(a, b, 0.0, &mut HashMap::new()).unwrap() {
            Relation::Sharing(volume) => volume,
            _ => 0.0,
        };
        assert_eq!(shared, thorough(a, b), "{name}");
        assert!((shared - expected).abs() < 1e-6 * expected.max(1.0), "{name}: {shared}, expected {expected}");
    }
}

#[test]
fn t_worker_05_the_quick_look_misses_nothing_that_shares_volume() {
    let here = DAffine3::IDENTITY;
    let at = |x: f64, y: f64, z: f64| DAffine3::from_translation(DVec3::new(x, y, z));
    let volume_of_ball = |radius: f64| 4.0 / 3.0 * PI * radius.powi(3);

    let hole = part(vec![ring(2.0 * RADIUS, RADIUS)]);
    for (radius, expected) in [
        (RADIUS - DEPTH, 0.0),
        (RADIUS, 0.0),
        (RADIUS + DEPTH, PI * ((RADIUS + DEPTH).powi(2) - RADIUS * RADIUS) * HEIGHT),
    ] {
        check("a pin in a hole", &hole, &part(vec![cylinder(radius)]), here, expected);
    }

    // The cup ends at the middle of the ball.
    let cup = part(vec![without(&moved(&cube(30.0), DVec3::new(0.0, 0.0, -15.0)), &ball(RADIUS))]);
    for (radius, expected) in [
        (RADIUS - DEPTH, 0.0),
        (RADIUS, 0.0),
        (RADIUS + DEPTH, (volume_of_ball(RADIUS + DEPTH) - volume_of_ball(RADIUS)) / 2.0),
    ] {
        check("a ball in a cup", &cup, &part(vec![ball(radius)]), here, expected);
    }

    let (small, large) = (part(vec![cube(2.0)]), part(vec![cube(20.0)]));
    let hollow = part(vec![without(&cube(20.0), &cube(10.0))]);
    check("a body inside another", &large, &small, at(3.0, 2.0, 1.0), 8.0);
    check("a body in the hollow of another", &hollow, &small, at(3.0, 2.0, 1.0), 0.0);
    check("a body in the wall of a hollow one", &hollow, &small, at(7.5, 0.0, 0.0), 8.0);
    check("flush bodies", &large, &small, at(11.0, 0.0, 0.0), 0.0);
    check("bodies that overlap a little", &large, &small, at(11.0 - DEPTH, 0.0, 0.0), 4.0 * DEPTH);

    let several = part(vec![cube(2.0), moved(&cube(2.0), DVec3::new(40.0, 0.0, 0.0))]);
    check("one of several bodies", &several, &large, at(51.0 - DEPTH, 0.0, 0.0), 4.0 * DEPTH);
    check("two of several bodies", &several, &several, at(39.0, 0.0, 0.0), 4.0);
    check("a part without bodies", &several, &part(vec![]), here, 0.0);
}

/// The triangles of a round body lie below its surface, how far depends on where one looks.
#[test]
#[ignore = "slow"]
fn t_worker_05_the_quick_look_finds_round_bodies_that_barely_overlap() {
    let (wheel, wall) = (part(vec![cylinder(RADIUS)]), part(vec![cube(50.0)]));
    let globe = part(vec![ball(RADIUS)]);
    // Two caps, each half as high as the bodies overlap.
    let lens = 2.0 * PI * (DEPTH / 2.0).powi(2) * (3.0 * RADIUS - DEPTH / 2.0) / 3.0;
    let cap = PI * DEPTH * DEPTH * (3.0 * RADIUS - DEPTH) / 3.0;
    for step in 0..12 {
        let turn = DAffine3::from_rotation_z(f64::from(step) * 0.13);
        let away = |distance: f64| turn * DAffine3::from_translation(DVec3::new(distance, 0.0, 0.0));
        check("a wheel at a wall", &wheel, &wall, away(RADIUS + 25.0 - DEPTH), slice(RADIUS, DEPTH));
        check("two wheels", &wheel, &wheel, away(2.0 * RADIUS - DEPTH), 2.0 * slice(RADIUS, DEPTH / 2.0));
        check("a ball at a wall", &globe, &wall, away(RADIUS + 25.0 - DEPTH), cap);
        check("two balls", &globe, &globe, away(2.0 * RADIUS - DEPTH), lens);
        check("two balls that only touch", &globe, &globe, away(2.0 * RADIUS), 0.0);
    }
}

/// The distances are the same only up to rounding.
#[test]
fn t_worker_05_portions_add_up_to_what_one_long_run_finds() {
    let wheel = part(vec![cylinder(RADIUS)]);
    let row: Vec<PlacedPart> =
        (0..6).map(|i| placed(&wheel, DAffine3::from_translation(DVec3::new(f64::from(i) * 19.9, 0.1, 0.0)))).collect();
    let groups = [0, 1, 2, 2, 3, 4];
    let compare = |from: u64, patience: Duration| match overlaps(&row, &groups, 0.0, from, patience).unwrap() {
        KernelResponse::Overlaps { found, next, .. } => (found, next),
        other => panic!("{other:?}"),
    };
    let (long, next) = compare(0, Duration::MAX);
    assert_eq!(long.iter().map(|overlap| (overlap.a, overlap.b)).collect::<Vec<_>>(), [(0, 1), (1, 2), (3, 4), (4, 5)]);
    assert_eq!(next, None);

    let (mut portions, mut from) = (Vec::new(), 0);
    for pair in 1..=15 {
        let (found, next) = compare(from, Duration::ZERO);
        assert_eq!(next, (pair < 15).then_some(pair));
        portions.extend(found);
        from = pair;
    }
    assert_eq!(portions, long);
}
