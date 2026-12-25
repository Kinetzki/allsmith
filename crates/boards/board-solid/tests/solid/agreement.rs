//! What a plate says about itself has to be what the kernel says about the solid that it builds. Joints are made with
//! the one, dimensions with the other, and both are saved.

use std::fmt::Debug;

use allsmith_doc_model::ShapeRef;
use allsmith_kernel_proto::{BodyTopology, EdgeInfo, FaceInfo};

use crate::samples::plates;

/// In millimetres. It is the finest step on a board, and all other tolerances follow from it.
const PLACE: f64 = 1e-6;
/// Turns something as large as the largest board, which is a metre, by no more than that.
const DIRECTION: f64 = PLACE / 1_000.0;
/// Of an area or volume: as much as a nanometre is of a millimetre.
const SHARE: f64 = 1e-6;

#[test]
#[ignore = "slow"]
fn t_solid_01_a_plate_describes_itself_as_the_kernel_describes_it() {
    let mut found = Vec::new();
    for (name, bench) in plates() {
        let board = bench.solid();
        let mut comparison = Comparison::default();
        comparison.compare(&board.plate.topology.bodies[0], &bench.built(&board));
        found.extend(comparison.differences.into_iter().take(10).map(|difference| format!("{name}: {difference}")));
    }
    assert!(found.is_empty(), "{found:#?}");
}

#[derive(Default)]
struct Comparison {
    differences: Vec<String>,
}

impl Comparison {
    fn compare(&mut self, ours: &BodyTopology, kernels: &BodyTopology) {
        self.same("body", &ours.body, &kernels.body);
        self.close("volume", &[ours.volume], &[kernels.volume], kernels.volume * SHARE);
        self.close("area", &[ours.area], &[kernels.area], kernels.area * SHARE);
        self.close("lowest corner", &ours.bounds_min, &kernels.bounds_min, PLACE);
        self.close("highest corner", &ours.bounds_max, &kernels.bounds_max, PLACE);

        let (our_faces, their_faces) = (in_order(&ours.faces), in_order(&kernels.faces));
        self.same("faces", &references(&our_faces), &references(&their_faces));
        our_faces.iter().zip(their_faces).for_each(|(ours, kernels)| self.compare_faces(ours, kernels));
        let (our_edges, their_edges) = (in_order(&ours.edges), in_order(&kernels.edges));
        self.same("edges", &references(&our_edges), &references(&their_edges));
        our_edges.iter().zip(their_edges).for_each(|(ours, kernels)| self.compare_edges(ours, kernels));
    }

    fn compare_faces(&mut self, ours: &FaceInfo, kernels: &FaceInfo) {
        let name = &ours.reference.name;
        self.same(&format!("surface of {name}"), &ours.surface, &kernels.surface);
        self.close(&format!("origin of {name}"), &ours.origin, &kernels.origin, PLACE);
        self.close(&format!("direction of {name}"), &ours.direction, &kernels.direction, DIRECTION);
        self.close(&format!("x of {name}"), &ours.x_direction, &kernels.x_direction, DIRECTION);
        self.close(&format!("area of {name}"), &[ours.area], &[kernels.area], kernels.area * SHARE);
        self.close(&format!("radius of {name}"), &radius(ours.radius), &radius(kernels.radius), PLACE);
    }

    fn compare_edges(&mut self, ours: &EdgeInfo, kernels: &EdgeInfo) {
        let name = &ours.reference.name;
        self.same(&format!("curve of {name}"), &ours.curve, &kernels.curve);
        self.close(&format!("start of {name}"), &ours.start, &kernels.start, PLACE);
        self.close(&format!("end of {name}"), &ours.end, &kernels.end, PLACE);
        self.close(&format!("origin of {name}"), &ours.origin, &kernels.origin, PLACE);
        self.close(&format!("direction of {name}"), &ours.direction, &kernels.direction, DIRECTION);
        self.close(&format!("x of {name}"), &ours.x_direction, &kernels.x_direction, DIRECTION);
        self.close(&format!("length of {name}"), &[ours.length], &[kernels.length], 2.0 * PLACE);
        self.close(&format!("radius of {name}"), &radius(ours.radius), &radius(kernels.radius), PLACE);
    }

    fn same<T: PartialEq + Debug>(&mut self, what: &str, ours: &T, kernels: &T) {
        if ours != kernels {
            self.differences.push(format!("{what} is {ours:?} and not {kernels:?}"));
        }
    }

    fn close(&mut self, what: &str, ours: &[f64], kernels: &[f64], tolerance: f64) {
        let is_close = ours.iter().zip(kernels).all(|(ours, kernels)| (ours - kernels).abs() <= tolerance);
        if ours.len() != kernels.len() || !is_close {
            self.differences.push(format!("{what} is {ours:?} and not {kernels:?}"));
        }
    }
}

fn radius(radius: Option<f64>) -> Vec<f64> {
    radius.into_iter().collect()
}

trait Named {
    fn reference(&self) -> &ShapeRef;
}

impl Named for FaceInfo {
    fn reference(&self) -> &ShapeRef {
        &self.reference
    }
}

impl Named for EdgeInfo {
    fn reference(&self) -> &ShapeRef {
        &self.reference
    }
}

fn in_order<T: Named>(shapes: &[T]) -> Vec<&T> {
    let mut shapes: Vec<&T> = shapes.iter().collect();
    shapes.sort_by_key(|shape| (&shape.reference().name, &shape.reference().neighbors));
    shapes
}

fn references<'a, T: Named>(shapes: &[&'a T]) -> Vec<&'a ShapeRef> {
    shapes.iter().map(|shape| shape.reference()).collect()
}
