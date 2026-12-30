//! T-SEAT-05: shapes and footprints that say little.

use std::time::Instant;

use allsmith_electronics_model::{Board, Footprint};
use allsmith_mesh_data::Mesh;
use allsmith_shape_placer::places;

use crate::support::{TIME, blocks, flat, part, plated};

/// A ball of 10 mm with twice as many triangles as this times itself.
fn ball(steps: u32) -> Mesh {
    let mut mesh = Mesh::default();
    for (up, around) in (0..=steps).flat_map(|up| (0..=steps).map(move |around| (up, around))) {
        let [up, around] = [up, 2 * around].map(|step| step as f32 * std::f32::consts::PI / steps as f32);
        mesh.positions.extend([up.sin() * around.cos(), up.sin() * around.sin(), up.cos()].map(|side| 5.0 * side));
    }
    for (up, around) in (0..steps).flat_map(|up| (0..steps).map(move |around| (up, around))) {
        let corner = up * (steps + 1) + around;
        let below = corner + steps + 1;
        mesh.indices.extend([corner, below, below + 1, corner, below + 1, corner + 1]);
    }
    mesh
}

#[test]
fn t_seat_05_there_is_always_a_place_and_soon() {
    let sheet = Mesh {
        positions: vec![0.0, 0.0, 0.0, 9.0, 0.0, 0.0, 9.0, 4.0, 0.0],
        indices: vec![0, 1, 2],
        ..Mesh::default()
    };
    let broken = Mesh { positions: vec![f32::NAN; 9], indices: vec![0, 1, 2, 7, 8, 9], ..Mesh::default() };
    let shapes = [
        ("no triangles", Mesh::default()),
        ("a flat sheet", sheet),
        ("nothing that is a number", broken),
        ("200,000 triangles", ball(317)),
        ("a thousand times too large", blocks(&[[[0.0; 3], [9_000.0, 4_000.0, 2_000.0]]])),
        ("a thousand times too small", blocks(&[[[0.0; 3], [0.009, 0.004, 0.002]]])),
    ];
    let known = part(vec![plated("1", [-2_000, 0]), flat("2", [2_000, 0])], [8_000, 4_000]);
    let footprints = [
        ("pads and an outline", known.clone()),
        ("no pads", Footprint { pads: Vec::new(), ..known.clone() }),
        ("no outline", Footprint { drawings: Vec::new(), ..known.clone() }),
        ("neither", Footprint { pads: Vec::new(), drawings: Vec::new(), ..known }),
    ];
    for (shape_name, shape) in &shapes {
        for (footprint_name, footprint) in &footprints {
            let start = Instant::now();
            let found = places(footprint, shape, Board::USUAL_THICKNESS);
            let took = start.elapsed();
            assert!((1..=6).contains(&found.len()), "{} places: {shape_name}, {footprint_name}", found.len());
            assert!(took <= TIME, "{took:?}: {shape_name}, {footprint_name}");
        }
    }
}
