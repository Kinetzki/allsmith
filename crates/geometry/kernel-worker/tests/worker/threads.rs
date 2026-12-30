//! Real threads on shafts and in holes.

use std::{
    f64::consts::PI,
    time::{Duration, Instant},
};

use allsmith_doc_model::{AxisRef, BodyOperation, FeatureId, FeatureKind, PlaneRef, ShapeRef};
use allsmith_kernel_proto::{FaceInfo, KernelError, SurfaceKind};

use crate::{
    checks::{assert_close, assert_sound},
    interference::overlaps,
    part::{GROUND, Kernel, Part},
    shapes::{CUT, INTERSECT, JOIN, NEW, extrude},
};

#[derive(Clone, Copy, Default)]
struct Thread {
    pitch: f64,
    length: Option<f64>,
    from_end: bool,
    left_handed: bool,
    play: f64,
}

impl Thread {
    fn step(self, face: ShapeRef) -> FeatureKind {
        let Self { pitch, length, from_end, left_handed, play } = self;
        FeatureKind::Thread { face, pitch, length, from_end, left_handed, play }
    }
}

const M6: Thread = Thread { pitch: 1.0, length: None, from_end: false, left_handed: false, play: 0.0 };

fn cylinder(part: &mut Part, from: f64, radius: f64, height: f64, operation: BodyOperation) -> FeatureId {
    let sketch = part.sketch(PlaneRef::Xy { offset: from }, |draw| {
        draw.circle([0.0, 0.0], radius);
    });
    part.add(extrude(sketch, height, operation))
}

fn is_round(face: &FaceInfo, radius: f64) -> bool {
    face.surface == SurfaceKind::Cylinder && face.radius.is_some_and(|is| (is - radius).abs() < 1e-9)
}

fn round_face(part: &Part, radius: f64) -> ShapeRef {
    part.face(|face| is_round(face, radius)).reference
}

fn shaft(radius: f64, length: f64) -> Part {
    let mut part = Part::new();
    cylinder(&mut part, 0.0, radius, length, NEW);
    part
}

/// A round nut, which is a tube.
fn tube(radius: f64, length: f64) -> Part {
    let mut part = shaft(radius + 4.0, length);
    cylinder(&mut part, 0.0, radius, length, CUT);
    part
}

/// What a groove takes away in one turn: a trapezoid that goes around the axis. Its widths are measured where it opens
/// and at its bottom.
fn volume_of_turn(radius: f64, into: f64, [open, bottom]: [f64; 2], depth: f64) -> f64 {
    let to_middle = depth / 3.0 * (open + 2.0 * bottom) / (open + bottom);
    2.0 * PI * (radius + into * to_middle) * (open + bottom) / 2.0 * depth
}

fn turn_on_shaft(radius: f64, pitch: f64) -> f64 {
    volume_of_turn(radius, -1.0, [pitch * 7.0 / 8.0, pitch / 6.0], 17.0 / 24.0 * 0.75_f64.sqrt() * pitch)
}

fn turn_in_hole(radius: f64, pitch: f64) -> f64 {
    volume_of_turn(radius, 1.0, [pitch * 3.0 / 4.0, pitch / 8.0], 5.0 / 8.0 * 0.75_f64.sqrt() * pitch)
}

#[track_caller]
fn assert_about(volume: f64, expected: f64) {
    assert!((volume - expected).abs() < 1e-3 * expected, "{volume}, expected {expected}");
}

#[test]
fn t_worker_29_a_thread_takes_away_what_its_form_says() {
    for left_handed in [false, true] {
        let mut part = shaft(3.0, 5.0);
        let face = round_face(&part, 3.0);
        part.add(Thread { left_handed, ..M6 }.step(face));
        assert_about(part.volume(), PI * 9.0 * 5.0 - 5.0 * turn_on_shaft(3.0, 1.0));
        assert_sound(&part);
    }
    let mut part = tube(2.5, 5.0);
    let (before, face) = (part.volume(), round_face(&part, 2.5));
    part.add(M6.step(face));
    assert_about(part.volume(), before - 5.0 * turn_in_hole(2.5, 1.0));
    assert_sound(&part);
}

#[test]
fn t_worker_29_play_moves_the_whole_thread_back() {
    let play = 0.1;
    let mut part = shaft(3.0, 5.0);
    let face = round_face(&part, 3.0);
    part.add(Thread { play, ..M6 }.step(face.clone()));
    assert_about(part.volume(), PI * 2.9 * 2.9 * 5.0 - 5.0 * turn_on_shaft(2.9, 1.0));
    assert_sound(&part);
    let names = part.topology().bodies.remove(0).faces.into_iter().filter(|face| is_round(face, 2.9));
    assert!(names.map(|face| face.reference.name).all(|name| name == face.name));

    let mut part = tube(2.5, 5.0);
    let face = round_face(&part, 2.5);
    part.add(Thread { play, ..M6 }.step(face));
    assert_about(part.volume(), PI * (6.5 * 6.5 - 2.6 * 2.6) * 5.0 - 5.0 * turn_in_hole(2.6, 1.0));
    assert_sound(&part);
}

/// A shaft of 3 mm radius and 10 mm length under a head.
fn bolt(kernel: &Kernel) -> Part {
    let mut part = Part::on(kernel);
    cylinder(&mut part, 0.0, 3.0, 10.0, NEW);
    cylinder(&mut part, 10.0, 5.0, 4.0, JOIN);
    part
}

const BOLT: f64 = PI * (9.0 * 10.0 + 25.0 * 4.0);

/// What is left of the part between two heights.
fn volume_between(mut part: Part, from: f64, to: f64) -> f64 {
    cylinder(&mut part, from, 20.0, to - from, INTERSECT);
    part.volume()
}

#[test]
fn t_worker_29_a_thread_stops_where_it_should() {
    let threaded = |thread: Thread| {
        let mut part = bolt(&Kernel::default());
        let face = round_face(&part, 3.0);
        part.add(thread.step(face));
        assert_sound(&part);
        part
    };
    let turn = turn_on_shaft(3.0, 1.0);

    // From the free end: the shaft above it is as it was.
    let part = threaded(Thread { length: Some(4.0), ..M6 });
    let taken = BOLT - part.volume();
    assert!((3.0 * turn..4.0 * turn).contains(&taken), "{taken}");
    assert_close(volume_between(part, 4.0, 14.0), BOLT - PI * 9.0 * 4.0);

    // From the head, which stays whole.
    let part = threaded(Thread { length: Some(4.0), from_end: true, ..M6 });
    let taken = BOLT - part.volume();
    assert!((2.0 * turn..4.0 * turn).contains(&taken), "{taken}");
    assert_close(volume_between(part, 0.0, 6.0), PI * 9.0 * 6.0);

    // Longer than the face is all of it, with play too.
    for play in [0.0, 0.1] {
        let part = threaded(Thread { length: Some(500.0), play, ..M6 });
        assert!(BOLT - part.volume() > 9.0 * turn);
        assert_close(volume_between(part, 10.0, 14.0), PI * 25.0 * 4.0);
    }
}

/// The groove runs out into a chamfer and into a narrow neck, but not into the shoulder behind that.
#[test]
fn t_worker_29_a_thread_runs_out_into_the_open() {
    let mut part = Part::new();
    cylinder(&mut part, 0.0, 3.0, 6.0, NEW);
    let free_end = part.edge(|edge| edge.radius == Some(3.0) && edge.origin[2].abs() < 1e-9).reference;
    cylinder(&mut part, 6.0, 2.2, 1.2, JOIN);
    cylinder(&mut part, 7.2, 5.0, 2.0, JOIN);
    part.add(FeatureKind::Chamfer { edges: vec![free_end], distance: 0.8, second: None });
    let (before, face) = (part.volume(), round_face(&part, 3.0));
    part.add(M6.step(face));
    assert_sound(&part);
    // It cuts into the chamfer too, so it takes more than from the 5.2 mm that are left of the shaft.
    let taken = before - part.volume();
    assert!((5.2..6.0).contains(&(taken / turn_on_shaft(3.0, 1.0))), "{taken}");
    assert_close(volume_between(part, 7.2, 9.2), PI * 25.0 * 2.0);
}

#[test]
fn t_worker_29_the_floor_of_a_hole_stays_whole() {
    let mut part = shaft(8.0, 12.0);
    cylinder(&mut part, 3.0, 2.5, 9.0, CUT);
    let below = PI * 64.0 * 3.0;
    let face = round_face(&part, 2.5);
    part.add(Thread { play: 0.1, ..M6 }.step(face));
    assert_sound(&part);
    assert_close(volume_between(part, 0.0, 3.0), below);
}

#[test]
fn t_worker_29_threads_that_cannot_be_cut_are_refused_with_the_reason() {
    let refused = |mut part: Part, face: ShapeRef, thread: Thread| {
        let before = part.volume();
        let reason = match part.try_add(thread.step(face)) {
            Err(KernelError::Rejected { reason }) => reason,
            other => panic!("{other:?}"),
        };
        assert_close(part.volume(), before);
        reason
    };
    let on_shaft = |length: f64, thread: Thread| {
        let part = shaft(3.0, length);
        let face = round_face(&part, 3.0);
        refused(part, face, thread)
    };
    let fine = Thread { pitch: 0.5, ..M6 };
    assert!(on_shaft(75.4, fine).starts_with("the thread would have 151 turns, and more than 150"));
    let of_length = |length: f64| Thread { length: Some(length), ..fine };
    assert!(on_shaft(200.0, of_length(75.4)).starts_with("the thread would have 151 turns"));
    let coarse = Thread { pitch: 3.1, ..M6 };
    assert_eq!(on_shaft(30.0, coarse), "a pitch of 3.1 mm is too large for a diameter of 6 mm");
    let short = "the thread is too short: at least one whole turn has to fit";
    assert_eq!(on_shaft(0.9, M6), short);
    assert_eq!(on_shaft(30.0, Thread { length: Some(0.9), ..M6 }), short);
    let too_much = "the play must be from 0 to a quarter of the pitch";
    for play in [-0.01, 0.26, f64::NAN] {
        assert_eq!(on_shaft(30.0, Thread { play, ..M6 }), too_much);
    }

    let part = shaft(3.0, 10.0);
    let top = part.face_facing([0.0, 0.0, 1.0]);
    assert_eq!(refused(part, top, M6), "a thread needs the round side of a shaft or of a hole");

    let mut half = Part::new();
    let sketch = half.sketch(GROUND, |draw| {
        draw.polygon(&[[0.0, 0.0], [3.0, 0.0], [3.0, 10.0], [0.0, 10.0]]);
    });
    half.add(FeatureKind::Revolve { sketch, axis: AxisRef::Y, angle: 180.0, operation: NEW });
    let side = round_face(&half, 3.0);
    assert_eq!(refused(half, side, M6), "a thread needs a round face that goes all the way around");
}

/// The nut is on the bolt's shaft, a part of the way along it.
#[test]
#[ignore = "slow"]
fn t_worker_29_a_screw_fits_into_its_nut() {
    let kernel = Kernel::default();
    for (left_handed, play) in [(false, 0.1), (true, 0.1), (false, 0.0)] {
        let start = Instant::now();
        let mut screw = bolt(&kernel);
        let side = round_face(&screw, 3.0);
        screw.add(Thread { left_handed, play, length: Some(9.0), ..M6 }.step(side));

        let mut nut = Part::on(&kernel);
        cylinder(&mut nut, 1.8, 5.5, 5.0, NEW);
        cylinder(&mut nut, 1.8, 2.5, 5.0, CUT);
        let hole = round_face(&nut, 2.5);
        nut.add(Thread { left_handed, play, ..M6 }.step(hole));
        let taken = start.elapsed();
        assert!(taken < Duration::from_secs(10), "{taken:?}");

        let shared = |along: f64| -> f64 {
            let items = vec![screw.placed("screw", [0.0; 3]), nut.placed("nut", [0.0, 0.0, along])];
            overlaps(&kernel, items).iter().map(|overlap| overlap.volume).sum()
        };
        assert!(shared(0.0) < 1e-3, "{}", shared(0.0));
        assert!(shared(0.5) > 5.0, "{}", shared(0.5));
        assert!(shared(1.0) < 1e-3, "a whole turn further on: {}", shared(1.0));
    }
}
