//! Boards that make no sense, and those that would take too long.

use std::{
    f64::consts::TAU,
    io,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use allsmith_board_surface::{colors, painted};
use allsmith_copper_geometry::testing::{Scene, long, mm, placed, polygon, size, surface_pad};
use allsmith_electronics_model::{
    PadBase, PadDrawing, PadShape, Shape, Side,
    testing::{chip, large},
};
use allsmith_electronics_state::BoardState;

use crate::support::{Place, add_pad, add_text, paint, plate, scene, state};

/// The limits hold for the program that people get. Without its optimizations, the same work takes far longer.
const ALLOWANCE: u32 = if cfg!(debug_assertions) { 10 } else { 1 };

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl io::Write for Log {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Says how long that took.
#[track_caller]
fn assert_stays_plain(state: &BoardState, reason: &str) -> Duration {
    let plain = plate(state);
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt().with_ansi(false).with_writer(move || writer.clone()).finish();
    let started = Instant::now();
    let shape = tracing::subscriber::with_default(subscriber, || painted(&plain, state));
    let elapsed = started.elapsed();
    assert!(Arc::ptr_eq(&plain, &shape), "the plate stays as it is");
    let log = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    assert!(log.contains("shown without paint") && log.contains(reason), "{log}");
    elapsed
}

#[track_caller]
fn assert_stays_plain_soon(scene: Scene, reason: &str) {
    let elapsed = assert_stays_plain(&state(scene), reason);
    println!("decided within {elapsed:?}");
    assert!(elapsed < Duration::from_secs(1) * ALLOWANCE, "{elapsed:?}");
}

#[test]
#[ignore = "slow"]
fn t_surface_06_lines_that_all_cross_each_other_are_not_painted() {
    const LINES: usize = 10_000;
    let far = LINES as f64 * 0.3;
    let mut scene = scene(2, [far, far]);
    for line in 0..LINES {
        let at = 0.15 + line as f64 * 0.3;
        scene.track("F.Cu", [0.0, at], [far, at]);
        scene.track("F.Cu", [at, 0.0], [at, far]);
    }
    assert_stays_plain_soon(scene, "pairs of lines");
}

#[test]
#[ignore = "slow"]
fn t_surface_06_round_things_that_cross_each_other_dozens_of_times_are_not_painted() {
    let mut wide_lines = scene(2, [100.0, 100.0]);
    for line in 0..1_999 {
        let (sin, cos) = (TAU * f64::from(line) / 1_999.0).sin_cos();
        let points = vec![mm(50.0, 50.0), mm(50.0 + 40.0 * cos, 50.0 + 40.0 * sin)];
        wide_lines.drawing("F.Cu", Shape::Lines { points }, 10.0, false);
    }
    assert_stays_plain_soon(wide_lines, "pairs of lines");

    let mut circles = scene(2, [250.0, 250.0]);
    for circle in 0..1_900 {
        // The smaller ones have 316 corners and the larger ones 320, so they cross at all of them.
        let radius = long(101.176 + f64::from(circle % 2) * 0.002);
        circles.drawing("F.SilkS", Shape::Circle { center: mm(125.0, 125.0), radius }, 0.0, true);
    }
    assert_stays_plain_soon(circles, "pairs of lines");
}

#[test]
#[ignore = "slow"]
fn t_surface_06_outlines_of_millions_of_lines_are_not_painted() {
    let mut scene = scene(2, [1_000.0, 1_000.0]);
    for line in 0..40_000 {
        let [x, y] = [line % 200, line / 200].map(|place| 5.0 + f64::from(place) * 4.9);
        scene.drawing("F.SilkS", Shape::Circle { center: mm(x, y), radius: long(2.4) }, 0.0, true);
    }
    assert_stays_plain_soon(scene, "lines");
}

#[test]
#[ignore = "slow"]
fn t_surface_06_more_than_a_million_triangles_are_not_painted() {
    const DISCS: usize = 60;
    let far = DISCS as f64 * 201.0;
    let mut scene = scene(2, [far, far]);
    for index in 0..DISCS * DISCS {
        let [x, y] = [index % DISCS, index / DISCS].map(|place| 100.5 + place as f64 * 201.0);
        scene.drawing("F.SilkS", Shape::Circle { center: mm(x, y), radius: long(100.0) }, 0.0, true);
    }
    assert_stays_plain(&state(scene), "triangles");
}

#[test]
fn t_surface_06_boards_that_make_no_sense_are_painted_as_well() {
    let mut scene = scene(2, [30.0, 20.0]);
    // It crosses itself, and what lies in its middle belongs to it.
    let star = [[0.0, 2.0], [1.2, -1.6], [-1.9, 0.6], [1.9, 0.6], [-1.2, -1.6]];
    let drawing = PadDrawing { shape: polygon(&star), width: long(0.0), filled: true };
    let shape = PadShape::Custom { base: PadBase::Circle, size: size(0.5, 0.5), drawings: vec![drawing] };
    add_pad(&mut scene, surface_pad(shape), [10.0, 10.0], Side::Front);
    let points: [Place; 2] = [[2.0, 2.0], [28.0, 2.0]];
    for layer in ["F.Cu", "F.Mask", "F.SilkS"] {
        scene.drawing(layer, Shape::Lines { points: points.map(|[x, y]| mm(x, y)).to_vec() }, 0.0, false);
    }
    scene.drawing("F.SilkS", polygon(&[[20.0, 10.0], [25.0, 10.0]]), 0.0, true);
    let [front, _] = paint(&state(scene));
    for place in [[10.0, 10.0], [10.0, 11.8], [8.4, 10.5]] {
        assert_eq!(front.seen(place), Some(colors::BARE_COPPER), "{place:?}");
    }
    assert_eq!(front.seen([15.0, 2.0]), Some(colors::GREEN), "a line without a width cannot be made");
}

#[test]
#[ignore = "slow"]
fn t_surface_07_a_large_board_is_painted_quickly() {
    let sample = large::circuit();
    let model = large::board(&sample);
    let mut scene = scene(4, [130.0, 90.0]);
    scene.board.tracks = model.tracks;
    for placement in &model.placements {
        scene.footprint(placed(chip("R"), placement.at, 0, Side::Front));
    }
    for (layer, line) in ["F.SilkS", "B.SilkS"].into_iter().flat_map(|layer| (0..10).map(move |line| (layer, line))) {
        add_text(&mut scene, layer, "Made for a test, version 2", [40.0, 5.0 + f64::from(line) * 8.0]);
    }
    let state = state(scene);
    let plain = plate(&state);
    // The computer may be busy with something else, so the best of a few counts.
    let times = (0..3).map(|_| {
        let started = Instant::now();
        let shape = painted(&plain, &state);
        assert!(!Arc::ptr_eq(&plain, &shape), "it is painted");
        (started.elapsed(), shape.mesh().indices.len() / 3)
    });
    let (elapsed, triangles) = times.min().unwrap();
    println!("{triangles} triangles in {elapsed:?}");
    assert!(elapsed < Duration::from_millis(500) * ALLOWANCE, "{elapsed:?}");
}
