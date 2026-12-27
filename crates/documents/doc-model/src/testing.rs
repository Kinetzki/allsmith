//! Small documents to test with.

use std::sync::Arc;

use allsmith_electronics_model::{Board, testing::Sample};

use crate::{
    BodyOperation, Command, EntityId, ExtrudeDirection, Feature, FeatureId, FeatureKind, PartId, PlaneRef, Point2,
    Sketch, SketchEntity, SketchGeometry,
};

/// A fully drawn but unconstrained rectangle with one corner at the plane's origin.
pub fn rectangle(plane: PlaneRef, width: f64, height: f64) -> Sketch {
    let entity = |geometry| SketchEntity { id: EntityId::new(), construction: false, geometry };
    let corners: [Point2; 4] = [[0.0, 0.0], [width, 0.0], [width, height], [0.0, height]];
    let points = corners.map(|at| entity(SketchGeometry::Point { at }));
    let line = |from: usize| entity(SketchGeometry::Line { start: points[from].id, end: points[(from + 1) % 4].id });
    let lines = [0, 1, 2, 3].map(line);
    Sketch { plane, entities: points.into_iter().chain(lines).collect(), constraints: Vec::new() }
}

pub fn sketch(plane: PlaneRef, width: f64, height: f64) -> Feature {
    let kind = FeatureKind::Sketch { sketch: rectangle(plane, width, height) };
    Feature { id: FeatureId::new(), name: String::new(), kind }
}

pub fn extrude(sketch: FeatureId, distance: f64, operation: BodyOperation) -> Feature {
    let direction = ExtrudeDirection::Normal;
    let kind = FeatureKind::Extrude { sketch, distance, direction, operation };
    Feature { id: FeatureId::new(), name: String::new(), kind }
}

/// A part holding one box, and the commands that make it.
pub struct BoxPart {
    pub part: PartId,
    pub sketch: FeatureId,
    pub extrude: FeatureId,
    pub commands: Vec<Command>,
}

/// The box spans `[0, 0, 0]` to `size`.
pub fn box_part(name: &str, size: [f64; 3]) -> BoxPart {
    let part = PartId::new();
    let sketch = sketch(PlaneRef::Xy { offset: 0.0 }, size[0], size[1]);
    let extrude = extrude(sketch.id, size[2], BodyOperation::NewBody);
    let (sketch_id, extrude_id) = (sketch.id, extrude.id);
    let add = |feature| Command::AddFeature { part, feature, after: None };
    let commands = vec![Command::AddPart { id: part, name: name.to_owned() }, add(sketch), add(extrude)];
    BoxPart { part, sketch: sketch_id, extrude: extrude_id, commands }
}

/// The commands that bring a circuit into a project, with its symbols and footprints and with this board of it.
pub fn electronics(sample: &Sample, board: Board) -> Vec<Command> {
    let symbols = sample.symbols.iter().map(|symbol| Command::AddSymbol { symbol: Arc::clone(symbol) });
    let footprints = sample.footprints.iter().map(|part| Command::AddFootprint { footprint: Arc::clone(part) });
    let models = sample.simulation_models.iter().map(Arc::clone);
    let models = models.map(|simulation_model| Command::AddSimulationModel { simulation_model });
    let circuit = Command::AddCircuit { circuit: Arc::new(sample.circuit.clone()) };
    let board = Command::AddBoard { board: Arc::new(board) };
    symbols.chain(footprints).chain(models).chain([circuit, board]).collect()
}
