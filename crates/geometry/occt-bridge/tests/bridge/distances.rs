//! How close bodies, faces and edges come to each other.

use allsmith_occt_bridge::{Distance, Meshed, Shape, nearest, transformed};

use crate::shapes::block;

/// Of the triangles of two flat bodies.
const STRAYS: f64 = 0.2;

fn moved(by: [f64; 3]) -> [f64; 12] {
    let [x, y, z] = by;
    [1.0, 0.0, 0.0, x, 0.0, 1.0, 0.0, y, 0.0, 0.0, 1.0, z]
}

fn meshed(shape: &Shape) -> Meshed {
    Meshed::new(shape, 0.05, 30.0).unwrap()
}

/// `second` is moved by `at`.
fn distance(first: &Shape, second: &Shape, at: [f64; 3], limit: f64) -> Option<Distance> {
    nearest(&[meshed(first)], &[meshed(second)], &moved(at), limit, STRAYS).unwrap()
}

fn face_at(shape: &Shape, middle: [f64; 3]) -> Shape {
    let place = shape.faces().unwrap().iter().position(|face| face.origin == middle).unwrap();
    shape.face(place).unwrap()
}

fn edge_at(shape: &Shape, middle: [f64; 3]) -> Shape {
    let place = shape.edges().unwrap().iter().position(|edge| edge.origin == middle).unwrap();
    shape.edge(place).unwrap()
}

#[test]
fn what_is_further_than_the_limit_is_not_found() {
    let block = block(10.0, 20.0, 30.0).shape;
    let at = [13.0, 24.0, 42.0];
    let closest = Distance { length: 13.0, first: [10.0, 20.0, 30.0], second: at };
    for (limit, expected) in [(f64::INFINITY, Some(closest)), (13.1, Some(closest)), (12.9, None), (0.0, None)] {
        assert_eq!(distance(&block, &block, at, limit), expected, "within {limit}");
    }
}

/// The nearest body is neither the first nor the last.
#[test]
fn the_nearest_of_several_bodies_counts() {
    let block = block(10.0, 10.0, 10.0).shape;
    let row = [0.0, 40.0, 80.0].map(|x| meshed(&transformed(&block, &moved([x, 0.0, 0.0])).unwrap().shape));
    let found = nearest(&row, &row[..1], &moved([43.0, 14.0, 22.0]), f64::INFINITY, STRAYS).unwrap().unwrap();
    assert_eq!(found.length, 160.0_f64.sqrt());
    let [along, across, up] = found.first;
    assert!((43.0..=50.0).contains(&along) && [across, up] == [10.0; 2], "two edges lie side by side there: {found:?}");
}

#[test]
fn a_single_face_or_edge_touches_what_it_goes_through() {
    let large = block(10.0, 10.0, 10.0).shape;
    let small = block(2.0, 2.0, 2.0).shape;
    let plate = block(30.0, 30.0, 1.0).shape;
    let (face, edge) = (face_at(&small, [1.0, 1.0, 0.0]), edge_at(&small, [1.0, 0.0, 0.0]));
    let (wide, long) = (face_at(&plate, [15.0, 15.0, 0.0]), edge_at(&plate, [15.0, 0.0, 0.0]));
    for (name, piece, at, expected) in [
        ("a face inside", &face, [4.0, 4.0, 4.0], 0.0),
        ("an edge inside", &edge, [4.0, 4.0, 4.0], 0.0),
        ("a face with all its corners outside", &wide, [-10.0, -10.0, 5.0], 0.0),
        ("an edge with both ends outside", &long, [-10.0, 5.0, 5.0], 0.0),
        ("a face above", &wide, [-10.0, -10.0, 13.0], 3.0),
        ("an edge above", &long, [-10.0, 5.0, 14.0], 4.0),
    ] {
        let found = distance(&large, piece, at, f64::INFINITY).unwrap();
        assert!((found.length - expected).abs() < 1e-7, "{name}: {found:?}");
        let back = distance(piece, &large, at.map(|value| -value), f64::INFINITY).unwrap();
        assert!((back.length - expected).abs() < 1e-7, "{name}, the other way round: {back:?}");
    }
    let crossed = distance(&wide, &long, [0.0, 7.0, 0.0], f64::INFINITY).unwrap();
    assert_eq!(crossed.length, 0.0, "{crossed:?}");
}

#[test]
fn only_faces_and_edges_that_are_there_can_be_taken() {
    let block = block(1.0, 2.0, 3.0).shape;
    assert!(block.face(5).is_ok() && block.edge(11).is_ok());
    assert!(block.face(6).is_err() && block.edge(12).is_err());
}
