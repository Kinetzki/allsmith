//! Files for laser cutters and 3D printers (D155).

use std::{collections::BTreeSet, path::PathBuf};

use allsmith_doc_model::{FeatureId, ModelRef, PartId, Point2, Point3, ShapeRef};
use allsmith_flat_files::{Curve, CutOut, ToPrint, WITHIN, cutting, printing};
use allsmith_kernel_proto::{Kernel, KernelError, KernelRequest, KernelResponse, OutlineCurve, Topology};
use allsmith_rebuilder::BuiltPart;
use allsmith_sketch_outline::{Loop, Segment, SegmentKind, cut_lines};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    Actor, ErrorCode, ExportFormat, ProjectView, Session, SessionError, SwitchedOff,
    exchange::{check_ending, switched_off},
    model::{Model, not_found},
};

/// What a laser cuts out of a plate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum FlatShape {
    /// As it looks from outside of the body.
    Face {
        part: PartId,
        face: ShapeRef,
    },
    Sketch {
        part: PartId,
        sketch: FeatureId,
    },
}

#[derive(Debug, Clone)]
pub struct CuttingRequest {
    /// Agents may write only inside the project folder.
    pub actor: Actor,
    pub shape: FlatShape,
    pub path: PathBuf,
    pub overwrite: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct CuttingFile {
    pub path: PathBuf,
    /// Width and height.
    pub size: Point2,
    /// Of the part whose face it is. The file is without them, and without what needs them (A722).
    pub switched_off: Vec<SwitchedOff>,
}

#[derive(Debug, Clone)]
pub struct PrintingRequest {
    /// Agents may write only inside the project folder.
    pub actor: Actor,
    pub parts: Vec<PartId>,
    pub path: PathBuf,
    pub overwrite: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct PrintingFile {
    pub path: PathBuf,
    /// As they follow one another in the file.
    pub parts: Vec<PrintedPart>,
    pub switched_off: Vec<SwitchedOff>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct PrintedPart {
    pub name: String,
    pub size: Point3,
}

impl Session {
    /// Writes a flat shape at its true size, and nothing else (A767).
    pub fn write_cutting(&self, request: &CuttingRequest) -> Result<CuttingFile, SessionError> {
        let CuttingRequest { actor, shape, path, overwrite } = request;
        if *actor == Actor::Agent {
            check_ending(path, ExportFormat::Cutting)?;
        }
        let view = self.view();
        let CutOut { file, corners: [low, high] } = view.cut_out(shape)?;
        let path = self.write_file(*actor, path, &file, *overwrite)?;
        let switched_off = match shape {
            FlatShape::Face { part, .. } => switched_off(&view.model().project, ModelRef::Part(*part)),
            FlatShape::Sketch { .. } => Vec::new(),
        };
        Ok(CuttingFile { path, size: [0, 1].map(|axis| rounded(high[axis] - low[axis])), switched_off })
    }

    /// Writes parts as one 3MF file. Each is an object with its name, where it stands in its own coordinates (A771).
    pub fn write_printing(&self, request: &PrintingRequest) -> Result<PrintingFile, SessionError> {
        let PrintingRequest { actor, parts, path, overwrite } = request;
        if *actor == Actor::Agent {
            check_ending(path, ExportFormat::ThreeMf)?;
        }
        let view = self.view();
        let parts = view.printable(parts)?;
        let file = printing(&parts.iter().map(Printable::to_print).collect::<Vec<_>>())?;
        let path = self.write_file(*actor, path, &file, *overwrite)?;
        let project = &view.model().project;
        let switched_off = parts.iter().flat_map(|part| switched_off(project, ModelRef::Part(part.id))).collect();
        Ok(PrintingFile { path, parts: parts.iter().map(Printable::printed).collect(), switched_off })
    }
}

/// A part that has a body.
struct Printable<'a> {
    id: PartId,
    name: &'a str,
    built: &'a BuiltPart,
}

impl Printable<'_> {
    /// The triangles are those of the 3D view and of STL files.
    fn to_print(&self) -> ToPrint<'_> {
        ToPrint { name: self.name, meshes: self.built.bodies.iter().map(|body| body.shape.mesh()).collect() }
    }

    fn printed(&self) -> PrintedPart {
        PrintedPart { name: self.name.to_owned(), size: size(&self.built.topology) }
    }
}

impl ProjectView<'_> {
    /// Fails as `write_cutting` would, so that nobody picks a file in vain.
    pub fn check_cutting(&self, shape: &FlatShape) -> Result<(), SessionError> {
        self.cut_out(shape).map(drop)
    }

    /// The same for `write_printing`, if that is quick to find out.
    pub fn check_printing(&self, parts: &[PartId]) -> Result<(), SessionError> {
        self.printable(parts).map(drop)
    }

    fn cut_out(&self, shape: &FlatShape) -> Result<CutOut, SessionError> {
        let model = self.model();
        let outlines: Vec<Vec<Curve>> = match shape {
            FlatShape::Face { part, face } => {
                let lost = || KernelError::RefLost { reference: face.clone() };
                let state = model.built_part(*part)?.final_state.ok_or_else(lost)?;
                let request = KernelRequest::Borders { state, face: face.clone(), within: WITHIN };
                let KernelResponse::Borders(borders) = self.kernel(model).call(request)? else {
                    return Err(KernelError::Crash.into());
                };
                borders.iter().map(|border| border.iter().map(of_face).collect()).collect()
            }
            FlatShape::Sketch { part, sketch } => {
                let lines = lines_of(model, *part, *sketch)?;
                lines.iter().map(|line| line.segments().map(of_sketch).collect()).collect()
            }
        };
        Ok(cutting(&outlines)?)
    }

    /// Each part once.
    fn printable(&self, parts: &[PartId]) -> Result<Vec<Printable<'_>>, SessionError> {
        if parts.is_empty() {
            return Err(SessionError::new(ErrorCode::InvalidArgs, "choose at least one part"));
        }
        let model = self.model();
        let mut seen = BTreeSet::new();
        let each = parts.iter().filter(|id| seen.insert(**id)).map(|id| {
            let part = model.project.part(*id).ok_or_else(|| not_found("part", id))?;
            let built = model.built_part(*id)?;
            if built.bodies.is_empty() {
                let message = format!("{} has no geometry to export", part.name);
                return Err(SessionError::new(ErrorCode::InvalidArgs, message));
            }
            Ok(Printable { id: *id, name: &part.name, built })
        });
        each.collect()
    }
}

/// Where the constraints hold them. The lines of a sketch that is broken or switched off can have other sizes than its
/// dimensions say.
fn lines_of(model: &Model, part: PartId, sketch: FeatureId) -> Result<Vec<Loop>, SessionError> {
    let steps = &model.project.part(part).ok_or_else(|| not_found("part", part))?.features;
    let step = steps.iter().find(|step| step.id == sketch).ok_or_else(|| not_found("feature", sketch))?;
    let solved = model.built_part(part)?.solved_sketch(step).map_err(|reason| {
        SessionError::new(ErrorCode::InvalidArgs, format!("{} cannot be cut out: {reason}", step.name))
    })?;
    Ok(cut_lines(&solved)?)
}

fn of_face(curve: &OutlineCurve) -> Curve {
    match *curve {
        OutlineCurve::Line { start, end } => Curve::Line { start: start.at, end: end.at },
        OutlineCurve::Arc { center, start, end } => Curve::Arc { center, start: start.at, end: end.at },
        OutlineCurve::Circle { center, radius } => Curve::Circle { center, radius },
    }
}

fn of_sketch(segment: &Segment) -> Curve {
    let Segment { kind, start, end, center, radius, clockwise } = *segment;
    match kind {
        SegmentKind::Line => Curve::Line { start, end },
        SegmentKind::Arc if clockwise => Curve::Arc { center, start: end, end: start },
        SegmentKind::Arc => Curve::Arc { center, start, end },
        SegmentKind::Circle => Curve::Circle { center, radius },
    }
}

/// Of all bodies together, along the axes of the part.
fn size(topology: &Topology) -> Point3 {
    [0, 1, 2].map(|axis| {
        let lowest = topology.bodies.iter().map(|body| body.bounds_min[axis]).fold(f64::INFINITY, f64::min);
        let highest = topology.bodies.iter().map(|body| body.bounds_max[axis]).fold(f64::NEG_INFINITY, f64::max);
        rounded(highest - lowest)
    })
}

/// To a millionth of a millimetre, because a difference shows how the numbers are kept.
fn rounded(length: f64) -> f64 {
    (length * 1e6).round() / 1e6
}
