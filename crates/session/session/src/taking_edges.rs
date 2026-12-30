//! Takes edges of the body into a sketch, as curves that follow them (D147).

use std::collections::BTreeSet;

use allsmith_doc_model::{
    Command, DocError, EntityId, FeatureId, PartId, Point2, Point3, ShapeKind, ShapeRef, SketchEdit, SketchEntity,
    SketchGeometry, limits::MAX_SKETCH_ENTITIES,
};
use allsmith_kernel_proto::{
    Kernel, KernelError, KernelRequest, KernelResponse, NotDrawn, OutlineCurve, OutlineEnd, OutlinedEdge, StateId,
};
use allsmith_rebuilder::SAME_CORNER;
use serde::Serialize;
use serde_json::json;
use ts_rs::TS;

use crate::{
    ChangeOutcome, ErrorCode, Session, SessionError, TakeEdgesRequest,
    labels::TAKE_EDGES,
    live_kernel::LiveKernel,
    model::{Model, not_found},
    session::logged,
    sketching::{find, sketched},
};

/// What became of edges that a sketch was to take over.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct TakenEdges {
    pub outcome: ChangeOutcome,
    /// New points and curves, where the edges are.
    pub made: Vec<SketchEntity>,
    pub left_out: Vec<LeftOutEdge>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct LeftOutEdge {
    pub edge: ShapeRef,
    /// The end of a sentence about the edge.
    pub reason: String,
}

impl Session {
    pub fn take_edges(&self, request: TakeEdgesRequest) -> Result<TakenEdges, SessionError> {
        let TakeEdgesRequest { actor, base_revision, part, sketch, shapes, construction } = request;
        logged(actor, "take_edges", || {
            let mut writer = self.begin(actor, base_revision)?;
            let before = find(&writer.model, part, sketch)?.clone();
            let kernel = LiveKernel { workshop: &self.workshop, model: &writer.model };
            let Taking { command, left_out } = take(&kernel, part, sketch, &shapes, construction)?;
            let outcome = self.change(&mut writer, actor, &[command], Some(TAKE_EDGES.to_owned()))?;
            let made = sketched(outcome.clone(), &before, find(&writer.model, part, sketch)?).made;
            Ok(TakenEdges { outcome, made, left_out })
        })
    }
}

/// The change that takes edges over, and those that it cannot take.
pub(crate) struct Taking {
    pub command: Command,
    pub left_out: Vec<LeftOutEdge>,
}

pub(crate) fn take(
    kernel: &LiveKernel<'_>,
    part: PartId,
    sketch: FeatureId,
    shapes: &[ShapeRef],
    construction: bool,
) -> Result<Taking, SessionError> {
    let drawn = find(kernel.model, part, sketch)?;
    let state = body_before(kernel.model, part, sketch, shapes)?;
    let known: Vec<_> = drawn.followers().collect();
    let asked = known.iter().map(|(_, edge)| *edge).chain(shapes).cloned().collect();
    let answer = kernel.call(KernelRequest::Outline { state, plane: drawn.plane.clone(), shapes: asked })?;
    let KernelResponse::Outline(rings) = answer else { return Err(KernelError::Crash.into()) };
    let mut edges = rings.into_iter().flatten();

    let mut pen = Pen::new(construction);
    for ((curve, _), edge) in known.iter().zip(edges.by_ref()) {
        pen.know(&curve.geometry, &edge);
    }
    let mut left_out: Vec<LeftOutEdge> = Vec::new();
    let mut seen = BTreeSet::new();
    for OutlinedEdge { edge, curve } in edges {
        if !seen.insert(edge.name.clone()) {
            continue;
        }
        let refused = |code| SessionError::from(code).with_details(json!({ "reference": edge }));
        let drawn = match curve {
            Err(NotDrawn::Lost) => return Err(refused(KernelError::RefLost { reference: edge.clone() })),
            Err(NotDrawn::Ambiguous) => return Err(refused(KernelError::RefAmbiguous { reference: edge.clone() })),
            Err(reason) => Err(reason.to_string()),
            Ok(curve) => pen.draw(&edge, curve).map_err(str::to_owned),
        };
        if let Err(reason) = drawn {
            left_out.push(LeftOutEdge { edge, reason });
        }
    }
    if pen.edits.is_empty() {
        return Err(nothing_to_take(&left_out));
    }
    Ok(Taking { command: Command::EditSketch { part, sketch, edits: pen.edits }, left_out })
}

fn nothing_to_take(left_out: &[LeftOutEdge]) -> SessionError {
    let message = match left_out {
        [] => "the face has no edges".to_owned(),
        [only] => format!("the sketch cannot take the edge over: it {}", only.reason),
        [first, ..] => {
            format!("the sketch cannot take any of the {} edges over; the first one {}", left_out.len(), first.reason)
        }
    };
    SessionError::new(ErrorCode::InvalidArgs, message).with_details(json!({ "left_out": left_out }))
}

/// The body as it is before the sketch. What comes later is not in it.
fn body_before(model: &Model, part: PartId, sketch: FeatureId, shapes: &[ShapeRef]) -> Result<StateId, SessionError> {
    let invalid = |field: String, reason: &str| DocError::InvalidArgs { field, reason: reason.to_owned() };
    if shapes.is_empty() {
        return Err(invalid("shapes".to_owned(), "must not be empty").into());
    }
    if shapes.len() > MAX_SKETCH_ENTITIES {
        return Err(invalid("shapes".to_owned(), "holds more than a sketch can take").into());
    }
    let steps = &model.project.part(part).ok_or_else(|| not_found("part", part))?.features;
    let at = steps.iter().position(|step| step.id == sketch).unwrap_or(steps.len());
    let (before, later) = steps.split_at(at);
    for (index, shape) in shapes.iter().enumerate() {
        if shape.features().iter().any(|creator| later.iter().any(|step| step.id == *creator)) {
            let noun = if shape.kind == ShapeKind::Face { "face" } else { "edge" };
            let reason = format!("the {noun} is made after the sketch, which can only follow what is there before it");
            return Err(invalid(format!("shapes[{index}]"), &reason).into());
        }
    }
    let states = &model.built_part(part)?.states;
    let state = before.iter().rev().find_map(|step| states.get(&step.id)).copied();
    state.ok_or_else(|| SessionError::new(ErrorCode::InvalidArgs, "there is no body before the sketch"))
}

/// Draws curves on edges. Those that meet in a corner of the body share a point.
struct Pen {
    construction: bool,
    corners: Vec<(Point3, EntityId)>,
    followed: BTreeSet<String>,
    drawn: Vec<OutlineCurve>,
    edits: Vec<SketchEdit>,
}

impl Pen {
    fn new(construction: bool) -> Self {
        Self { construction, corners: Vec::new(), followed: BTreeSet::new(), drawn: Vec::new(), edits: Vec::new() }
    }

    /// Takes note of an edge that the sketch already follows.
    fn know(&mut self, geometry: &SketchGeometry, outlined: &OutlinedEdge) {
        let Ok(curve) = outlined.curve else { return };
        self.followed.insert(outlined.edge.name.clone());
        self.drawn.push(curve);
        if let Some(ends) = ends(&curve)
            && let SketchGeometry::Line { start, end } | SketchGeometry::Arc { start, end, .. } = geometry
        {
            self.corners.extend(ends.map(|end| end.in_space).into_iter().zip([*start, *end]));
        }
    }

    fn draw(&mut self, edge: &ShapeRef, curve: OutlineCurve) -> Result<(), &'static str> {
        if self.followed.contains(&edge.name) {
            return Err("is followed already");
        }
        if ends(&curve).is_some_and(|[start, end]| is_same_corner(start.in_space, end.in_space)) {
            return Err("is too short to be drawn");
        }
        if self.drawn.iter().any(|known| is_same_curve(known, &curve)) {
            return Err("would lie on another one");
        }
        self.drawn.push(curve);
        let geometry = match curve {
            OutlineCurve::Line { start, end } => {
                SketchGeometry::Line { start: self.corner(start), end: self.corner(end) }
            }
            OutlineCurve::Arc { center, start, end } => {
                SketchGeometry::Arc { center: self.point(center), start: self.corner(start), end: self.corner(end) }
            }
            OutlineCurve::Circle { center, radius } => SketchGeometry::Circle { center: self.point(center), radius },
        };
        self.add(SketchEntity {
            construction: self.construction,
            follows: Some(edge.clone()),
            ..SketchEntity::new(geometry)
        });
        Ok(())
    }

    fn corner(&mut self, end: OutlineEnd) -> EntityId {
        let known = self.corners.iter().find(|(corner, _)| is_same_corner(*corner, end.in_space));
        if let Some((_, point)) = known {
            return *point;
        }
        let point = self.point(end.at);
        self.corners.push((end.in_space, point));
        point
    }

    fn point(&mut self, at: Point2) -> EntityId {
        self.add(SketchEntity::new(SketchGeometry::Point { at }))
    }

    fn add(&mut self, entity: SketchEntity) -> EntityId {
        let id = entity.id;
        self.edits.push(SketchEdit::AddEntity { entity });
        id
    }
}

fn ends(curve: &OutlineCurve) -> Option<[OutlineEnd; 2]> {
    match *curve {
        OutlineCurve::Line { start, end } | OutlineCurve::Arc { start, end, .. } => Some([start, end]),
        OutlineCurve::Circle { .. } => None,
    }
}

fn is_same_corner(a: Point3, b: Point3) -> bool {
    a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum::<f64>().sqrt() < SAME_CORNER
}

/// As where the two rims of an upright cylinder are seen from above.
fn is_same_curve(a: &OutlineCurve, b: &OutlineCurve) -> bool {
    let near = |a: Point2, b: Point2| (a[0] - b[0]).hypot(a[1] - b[1]) < SAME_CORNER;
    match (*a, *b) {
        (OutlineCurve::Line { start: a, end: b }, OutlineCurve::Line { start: c, end: d }) => {
            (near(a.at, c.at) && near(b.at, d.at)) || (near(a.at, d.at) && near(b.at, c.at))
        }
        (OutlineCurve::Arc { center, start, end }, OutlineCurve::Arc { center: middle, start: from, end: to }) => {
            near(center, middle) && near(start.at, from.at) && near(end.at, to.at)
        }
        (OutlineCurve::Circle { center, radius }, OutlineCurve::Circle { center: middle, radius: other }) => {
            near(center, middle) && (radius - other).abs() < SAME_CORNER
        }
        _ => false,
    }
}
