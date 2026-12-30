//! Draws what another program has saved as DXF into a sketch (A768 to A770).

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use allsmith_doc_model::{
    Command, EntityId, FeatureId, PartId, Point2, Sketch, SketchEdit, SketchEntity, SketchGeometry,
    limits::{MAX_LENGTH_MM, MAX_SKETCH_ENTITIES},
};
use allsmith_flat_files::{Curve, FlatFile, read};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use ts_rs::TS;

use crate::{
    Actor, ChangeOutcome, ErrorCode, FlatFileUnit, LeftOutOfFlatFile, Session, SessionError,
    error_mapping::while_importing, exchange::scope, labels::INSERT_DXF, session::logged, sketching::find,
};

#[derive(Debug, Clone)]
pub struct InsertDxfRequest {
    pub actor: Actor,
    /// The revision the caller last read. Required for agents.
    pub base_revision: Option<u64>,
    pub part: PartId,
    pub sketch: FeatureId,
    pub insertion: DxfInsertion,
}

/// Which file goes into a sketch, and where.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct DxfInsertion {
    pub path: PathBuf,
    /// What a length of 1 in the file means. When left out it is what the file says, or mm if it says nothing.
    #[serde(default)]
    pub unit: Option<FlatFileUnit>,
    /// Where the middle of the drawing goes. When left out it keeps the coordinates of the file.
    #[serde(default)]
    pub center: Option<Point2>,
    /// Draws lines that only help to place something.
    #[serde(default)]
    pub construction: bool,
}

/// What a sketch gets from a DXF file.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct DxfDrawing {
    /// Points and curves in millimetres. Curves that meet share a point, and nothing else holds them (A899).
    pub entities: Vec<SketchEntity>,
    /// The lowest and the highest corner of what is drawn.
    pub corners: [Point2; 2],
    pub unit: FlatFileUnit,
    /// Whether the file says itself what its unit is.
    pub names_unit: bool,
    /// How many ends had a small gap that is closed now.
    pub joined: usize,
    pub left_out: Vec<LeftOutOfFlatFile>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct InsertedDxf {
    pub outcome: ChangeOutcome,
    /// As it stands in the sketch now.
    pub drawing: DxfDrawing,
}

impl Session {
    /// What the user would get from the file, where the file has it. Changes nothing.
    pub fn read_dxf(&self, path: &Path, unit: Option<FlatFileUnit>) -> Result<DxfDrawing, SessionError> {
        self.admission().check(Actor::User)?;
        let drawing = DxfDrawing::new(self.flat_file(Actor::User, path, unit)?, None, false);
        check_count(&drawing, 0)?;
        Ok(drawing)
    }

    pub fn insert_dxf(&self, request: InsertDxfRequest) -> Result<InsertedDxf, SessionError> {
        let InsertDxfRequest { actor, base_revision, part, sketch, insertion } = request;
        logged(actor, "insert_dxf", || {
            let mut writer = self.begin(actor, base_revision)?;
            let drawing = self.dxf_for(actor, find(&writer.model, part, sketch)?, &insertion)?;
            let command = drawing.command(part, sketch);
            let outcome = self.change(&mut writer, actor, &[command], Some(INSERT_DXF.to_owned()))?;
            Ok(InsertedDxf { outcome, drawing })
        })
    }

    pub(crate) fn dxf_for(
        &self,
        actor: Actor,
        sketch: &Sketch,
        insertion: &DxfInsertion,
    ) -> Result<DxfDrawing, SessionError> {
        let DxfInsertion { path, unit, center, construction } = insertion;
        let drawing = DxfDrawing::new(self.flat_file(actor, path, *unit)?, *center, *construction);
        check_count(&drawing, sketch.entities.len())?;
        if drawing.corners.iter().flatten().any(|number| number.abs() > MAX_LENGTH_MM) {
            let message = format!(
                "the drawing would reach farther than {MAX_LENGTH_MM} mm from the origin of the sketch; put its middle \
                 closer to it, or choose another unit"
            );
            let details = json!({ "corners": drawing.corners });
            return Err(SessionError::new(ErrorCode::ImportFailed, message).with_details(details));
        }
        Ok(drawing)
    }

    fn flat_file(&self, actor: Actor, path: &Path, unit: Option<FlatFileUnit>) -> Result<FlatFile, SessionError> {
        let bytes = self.repository.read_external(path, scope(actor)).map_err(while_importing)?;
        Ok(read(&bytes, unit)?)
    }
}

/// A file with few enough curves can still have too many points for a sketch.
fn check_count(drawing: &DxfDrawing, known: usize) -> Result<(), SessionError> {
    let count = drawing.entities.len();
    if known + count <= MAX_SKETCH_ENTITIES {
        return Ok(());
    }
    let there = if known == 0 { String::new() } else { format!(", and the sketch has {known} already") };
    let message = format!(
        "the drawing has {count} points and curves{there}; a sketch can have at most {MAX_SKETCH_ENTITIES} of them"
    );
    let details = json!({ "count": count, "known": known, "at_most": MAX_SKETCH_ENTITIES });
    Err(SessionError::new(ErrorCode::ImportFailed, message).with_details(details))
}

impl DxfDrawing {
    fn new(file: FlatFile, center: Option<Point2>, construction: bool) -> Self {
        let FlatFile { curves, corners, unit, names_unit, joined, left_out } = file;
        let middle = between(corners[0], corners[1]);
        let by = center.map_or([0.0; 2], |center| [center[0] - middle[0], center[1] - middle[1]]);
        let mut pen = Pen { by, construction, ends: HashMap::new(), entities: Vec::new() };
        curves.iter().for_each(|curve| pen.draw(curve));
        let corners = corners.map(|corner| pen.moved(corner));
        Self { entities: pen.entities, corners, unit, names_unit, joined, left_out }
    }

    pub(crate) fn command(&self, part: PartId, sketch: FeatureId) -> Command {
        let edits = self.entities.iter().cloned().map(|entity| SketchEdit::AddEntity { entity }).collect();
        Command::EditSketch { part, sketch, edits }
    }
}

struct Pen {
    by: Point2,
    construction: bool,
    /// Ends that meet have exactly the same numbers in the file, down to the last bit.
    ends: HashMap<[u64; 2], EntityId>,
    entities: Vec<SketchEntity>,
}

impl Pen {
    fn draw(&mut self, curve: &Curve) {
        let geometry = match *curve {
            Curve::Line { start, end } => SketchGeometry::Line { start: self.end(start), end: self.end(end) },
            Curve::Arc { center, start, end } => {
                let [middle, from, to] = [center, start, end].map(|at| self.moved(at));
                let center = self.point(midway(middle, from, to));
                SketchGeometry::Arc { center, start: self.end(start), end: self.end(end) }
            }
            Curve::Circle { center, radius } => {
                SketchGeometry::Circle { center: self.point(self.moved(center)), radius }
            }
        };
        self.add(SketchEntity { construction: self.construction, ..SketchEntity::new(geometry) });
    }

    fn moved(&self, at: Point2) -> Point2 {
        [at[0] + self.by[0], at[1] + self.by[1]]
    }

    fn end(&mut self, at: Point2) -> EntityId {
        let key = at.map(f64::to_bits);
        if let Some(point) = self.ends.get(&key) {
            return *point;
        }
        let point = self.point(self.moved(at));
        self.ends.insert(key, point);
        point
    }

    fn point(&mut self, at: Point2) -> EntityId {
        self.add(SketchEntity::new(SketchGeometry::Point { at }))
    }

    fn add(&mut self, entity: SketchEntity) -> EntityId {
        let id = entity.id;
        self.entities.push(entity);
        id
    }
}

fn between(a: Point2, b: Point2) -> Point2 {
    [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]
}

/// The place next to `center` that is equally far from both ends. Files round their numbers, and the solver would
/// rather move the ends than accept an arc whose radius changes on the way.
fn midway(center: Point2, start: Point2, end: Point2) -> Point2 {
    let middle = between(start, end);
    let along = [end[0] - start[0], end[1] - start[1]];
    let aside = [center[0] - middle[0], center[1] - middle[1]];
    let off = (aside[0] * along[0] + aside[1] * along[1]) / (along[0].powi(2) + along[1].powi(2));
    [center[0] - along[0] * off, center[1] - along[1] * off]
}
