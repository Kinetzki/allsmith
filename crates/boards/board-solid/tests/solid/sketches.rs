//! T-SEAM-36: parts and boards read the same loops from a sketch.

use allsmith_board_solid::{BoardSolid, Source};
use allsmith_doc_model::{
    BodyOperation, EntityId, ExtrudeDirection, Feature, FeatureId, FeatureKind, PlaneRef, Point2, ShapeRef, Sketch,
    SketchEntity, SketchGeometry,
};
use allsmith_electronics_model::BoardId;
use allsmith_kernel_proto::{BodyTopology, Kernel, KernelRequest, StateId};
use allsmith_sketch_outline::outline;

use crate::support::{Bench, THICKNESS, topology};

/// A sketch drawn curve by curve, each with points of its own.
#[derive(Default)]
struct Drawing(Vec<SketchEntity>);

impl Drawing {
    fn add(&mut self, geometry: SketchGeometry) -> EntityId {
        let id = EntityId::new();
        self.0.push(SketchEntity { id, ..SketchEntity::new(geometry) });
        id
    }

    fn point(&mut self, at: Point2) -> EntityId {
        self.add(SketchGeometry::Point { at })
    }

    fn line(&mut self, start: Point2, end: Point2) {
        let (start, end) = (self.point(start), self.point(end));
        self.add(SketchGeometry::Line { start, end });
    }

    /// Counter-clockwise.
    fn arc(&mut self, center: Point2, start: Point2, end: Point2) {
        let [center, start, end] = [center, start, end].map(|at| self.point(at));
        self.add(SketchGeometry::Arc { center, start, end });
    }

    fn circle(&mut self, center: Point2, radius: f64) {
        let center = self.point(center);
        self.add(SketchGeometry::Circle { center, radius });
    }
}

fn lines_with_cutouts(draw: &mut Drawing) {
    let corners = [[0.0, 0.0], [40.0, 0.0], [40.0, 12.5], [22.0, 12.5], [22.0, 30.0], [0.0, 30.0]];
    let window = [[3.0, 3.0], [3.0, 8.0], [9.0, 8.0], [9.0, 3.0]];
    for polygon in [&corners[..], &window] {
        for (from, to) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
            draw.line(*from, *to);
        }
    }
    draw.circle([10.0, 20.0], 3.2);
}

/// Drawn in no particular order, and with lines that run against each other.
fn arcs_with_a_slot(draw: &mut Drawing) {
    draw.line([35.0, 20.0], [5.0, 20.0]);
    draw.line([5.0, 0.0], [35.0, 0.0]);
    draw.line([0.0, 5.0], [0.0, 15.0]);
    draw.line([40.0, 5.0], [40.0, 15.0]);
    draw.arc([5.0, 5.0], [0.0, 5.0], [5.0, 0.0]);
    draw.arc([35.0, 5.0], [35.0, 0.0], [40.0, 5.0]);
    draw.arc([35.0, 15.0], [40.0, 15.0], [35.0, 20.0]);
    draw.arc([5.0, 15.0], [5.0, 20.0], [0.0, 15.0]);
    draw.line([15.0, 8.0], [25.0, 8.0]);
    draw.line([15.0, 12.0], [25.0, 12.0]);
    draw.arc([15.0, 10.0], [15.0, 12.0], [15.0, 8.0]);
    draw.arc([25.0, 10.0], [25.0, 8.0], [25.0, 12.0]);
}

fn two_curves(draw: &mut Drawing) {
    draw.line([-15.0, 2.0], [15.0, 2.0]);
    draw.arc([0.0, 2.0], [15.0, 2.0], [-15.0, 2.0]);
}

type Draw = fn(&mut Drawing);

#[test]
fn t_seam_36_a_board_and_a_part_have_the_same_loops() {
    let sketches: [(&str, Draw, usize); 3] = [
        ("lines with cut-outs", lines_with_cutouts, 2 + 6 + 4 + 1),
        ("arcs with a slot", arcs_with_a_slot, 2 + 8 + 4),
        ("two curves", two_curves, 2 + 2),
    ];
    for (name, draw, faces) in sketches {
        let mut drawing = Drawing::default();
        draw(&mut drawing);
        let sketch = Sketch { plane: PlaneRef::Xy { offset: 0.0 }, entities: drawing.0, constraints: Vec::new() };
        let feature = FeatureId::new();
        let bench = Bench::with([]);
        let (board, part) = (as_board(&bench, &sketch, feature), as_part(&bench, &sketch, feature));
        assert_eq!(board.faces.len(), faces, "{name}");
        assert_eq!(references(&board), references(&part), "{name}");
        assert!((board.volume / part.volume - 1.0).abs() < 1e-9, "{name}: {} and {} mm³", board.volume, part.volume);
        let centers = board.center.into_iter().zip(part.center);
        assert!(
            centers.into_iter().all(|(a, b)| (a - b).abs() < 1e-7),
            "{name}: {:?} and {:?}",
            board.center,
            part.center
        );
    }
}

/// `feature` becomes the first part of all names, so that both sides can be compared.
fn as_board(bench: &Bench, sketch: &Sketch, feature: FeatureId) -> BodyTopology {
    let outline = outline(sketch).unwrap();
    let source = Source { board: BoardId(feature.0), outline: &outline, thickness: THICKNESS, footprints: &[] };
    bench.built(&BoardSolid::new(source, &bench.shapes, None).unwrap())
}

fn as_part(bench: &Bench, sketch: &Sketch, feature: FeatureId) -> BodyTopology {
    let drawn = Feature::new(FeatureKind::Sketch { sketch: sketch.clone() });
    let kind = FeatureKind::Extrude {
        sketch: drawn.id,
        distance: THICKNESS.mm(),
        direction: ExtrudeDirection::Normal,
        until: None,
        other_side: None,
        operation: BodyOperation::NewBody,
    };
    let extruded = Feature { id: feature, ..Feature::new(kind) };
    let states = [StateId([1; 32]), StateId([2; 32])];
    for (feature, input, output) in [(drawn, None, states[0]), (extruded, Some(states[0]), states[1])] {
        let feature = Box::new(feature);
        bench.worker.call(KernelRequest::Build { input, output, feature, import: None }).unwrap();
    }
    topology(&*bench.worker, states[1]).bodies.remove(0)
}

fn references(body: &BodyTopology) -> Vec<&ShapeRef> {
    let faces = body.faces.iter().map(|face| &face.reference);
    let mut references: Vec<&ShapeRef> = faces.chain(body.edges.iter().map(|edge| &edge.reference)).collect();
    references.sort_by_key(|reference| (&reference.name, &reference.neighbors));
    references
}
