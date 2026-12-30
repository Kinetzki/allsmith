//! Faces and edges, with the references that other tools take.

use allsmith_doc_model::{BoardId, BodyId, Member, PartId, Point3, ShapeKind};
use allsmith_kernel_proto::{BodyTopology, CurveKind, EdgeInfo, FaceInfo, SurfaceKind};
use allsmith_session::ProjectView;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    changes::to_json,
    errors,
    tool::{Outcome, Tool},
};

const GET_TOPOLOGY: &str = "\
Lists the bodies of a part with volume, area, `center` of gravity and bounding box, and their faces and edges. Use it \
to check sizes and to get a `reference` for fillets, chamfers, shells, sketch planes, axes, joints and dimensions. Pass a reference on exactly \
as it is. It stays valid when the part is rebuilt. With `board` instead of `part` it shows the plate of a board that \
stands in an assembly, for joints at its edges and holes.

Faces: `surface`, `origin` (middle of a flat face, or a point on the axis of a round one), `direction` (outward normal \
of a flat face, or the axis), `area`, `radius`.
Edges: `curve`, `start`, `end`, `origin` (middle of a line, or centre of a circle), `direction`, `length`, `radius`.

Filters are combined. `matches` counts everything that fits, `shapes` holds at most `limit` of it.

Top face of a box: get_topology {part, surface: \"plane\", direction: [0, 0, 1]}
Upright edges: get_topology {part, kind: \"edge\", curve: \"line\", direction: [0, 0, 1]}
Edges around the corner at 40,20,10: get_topology {part, kind: \"edge\", near: [40, 20, 10], limit: 3}
Hole of a board at 3,3: get_topology {board, surface: \"cylinder\", near: [3, 3, 0], limit: 1}";

const DEFAULT_LIMIT: usize = 50;
const MAX_LIMIT: usize = 500;
/// Directions within about one degree count as equal.
const SAME_DIRECTION: f64 = 0.9998;

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct GetTopology {
    part: Option<PartId>,
    board: Option<BoardId>,
    /// Only this body.
    body: Option<BodyId>,
    /// Only faces or only edges.
    kind: Option<ShapeKind>,
    /// Only faces of this form.
    surface: Option<SurfaceKind>,
    /// Only edges of this form.
    curve: Option<CurveKind>,
    /// Flat faces that look this way, and round faces and edges whose axis or line runs this way or the opposite one.
    /// Add `surface` plane to get flat faces only.
    direction: Option<Point3>,
    /// Sorts by the distance from this point, nearest first: to a straight edge itself, and to the `origin` of
    /// everything else.
    near: Option<Point3>,
    /// Shapes to return, 1 to 500. 50 when left out.
    limit: Option<usize>,
}

pub fn tools() -> Vec<Tool> {
    vec![Tool::reading("get_topology", GET_TOPOLOGY, get_topology)]
}

enum Shape<'a> {
    Face(&'a FaceInfo),
    Edge(&'a EdgeInfo),
}

fn get_topology(view: &ProjectView<'_>, arguments: GetTopology) -> Outcome {
    let of = match (arguments.part, arguments.board) {
        (Some(part), None) => Member::Part(part),
        (None, Some(board)) => Member::Board(board),
        _ => return Err(errors::invalid("name either a `part` or a `board`")),
    };
    let limit = arguments.limit.unwrap_or(DEFAULT_LIMIT);
    if !(1..=MAX_LIMIT).contains(&limit) {
        return Err(errors::invalid(format!("limit: must be between 1 and {MAX_LIMIT}")));
    }
    let direction = arguments.direction.map(unit).transpose()?;
    let topology = view.topology(of)?;

    let is_wanted_body = |body: &&BodyTopology| arguments.body.is_none_or(|wanted| wanted == body.body);
    let bodies: Vec<_> = topology.bodies.iter().filter(is_wanted_body).collect();
    let mut found: Vec<(BodyId, Shape)> = bodies
        .iter()
        .flat_map(|body| {
            let faces = body.faces.iter().map(Shape::Face);
            faces.chain(body.edges.iter().map(Shape::Edge)).map(|shape| (body.body, shape))
        })
        .filter(|(_, shape)| shape.fits(&arguments, direction))
        .collect();
    if let Some(point) = arguments.near {
        found.sort_by(|(_, a), (_, b)| a.distance_to(point).total_cmp(&b.distance_to(point)));
    }
    let shapes: Vec<Value> =
        found.iter().take(limit).map(|(body, shape)| shape.describe(*body)).collect::<Outcome<_>>()?;
    let bodies = bodies.iter().map(|body| {
        json!({
            "body": body.body,
            "volume": body.volume,
            "area": body.area,
            "center": body.center,
            "bounds_min": body.bounds_min,
            "bounds_max": body.bounds_max,
        })
    });
    let mut reply = json!({
        "revision": view.revision(),
        "bodies": bodies.collect::<Vec<_>>(),
        "matches": found.len(),
        "shapes": shapes,
    });
    // The noise behind a millionth would only cost the agent reading time.
    round(&mut reply, 6);
    Ok(reply)
}

impl Shape<'_> {
    fn fits(&self, wanted: &GetTopology, direction: Option<Point3>) -> bool {
        match self {
            Shape::Face(face) => {
                wanted.kind.is_none_or(|kind| kind == ShapeKind::Face)
                    && wanted.curve.is_none()
                    && wanted.surface.is_none_or(|surface| surface == face.surface)
                    && direction.is_none_or(|direction| {
                        let cosine = dot(direction, face.direction);
                        let either_way = face.surface != SurfaceKind::Plane;
                        cosine >= SAME_DIRECTION || either_way && cosine <= -SAME_DIRECTION
                    })
            }
            Shape::Edge(edge) => {
                wanted.kind.is_none_or(|kind| kind == ShapeKind::Edge)
                    && wanted.surface.is_none()
                    && wanted.curve.is_none_or(|curve| curve == edge.curve)
                    && direction.is_none_or(|direction| dot(direction, edge.direction).abs() >= SAME_DIRECTION)
            }
        }
    }

    fn distance_to(&self, point: Point3) -> f64 {
        let nearest = match self {
            Shape::Face(face) => face.origin,
            Shape::Edge(edge) if edge.curve == CurveKind::Line => nearest_between(edge.start, edge.end, point),
            Shape::Edge(edge) => edge.origin,
        };
        let apart = minus(point, nearest);
        dot(apart, apart).sqrt()
    }

    fn describe(&self, body: BodyId) -> Outcome {
        let mut shown = match self {
            Shape::Face(face) => to_json(face)?,
            Shape::Edge(edge) => to_json(edge)?,
        };
        shown["body"] = to_json(&body)?;
        Ok(shown)
    }
}

fn unit(direction: Point3) -> Outcome<Point3> {
    let length = dot(direction, direction).sqrt();
    if !(length > 1e-9 && length.is_finite()) {
        return Err(errors::invalid("direction: must not be zero"));
    }
    Ok(direction.map(|part| part / length))
}

fn dot(a: Point3, b: Point3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn minus(a: Point3, b: Point3) -> Point3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn nearest_between(start: Point3, end: Point3, point: Point3) -> Point3 {
    let along = minus(end, start);
    let length_squared = dot(along, along);
    if length_squared == 0.0 {
        return start;
    }
    let part = (dot(minus(point, start), along) / length_squared).clamp(0.0, 1.0);
    [0, 1, 2].map(|axis| start[axis] + along[axis] * part)
}

/// Every number in it that is not whole.
pub fn round(value: &mut Value, decimals: i32) {
    match value {
        Value::Number(number) if number.is_f64() => {
            if let Some(exact) = number.as_f64() {
                let steps = 10_f64.powi(decimals);
                // Adding zero turns -0 into 0.
                *value = json!((exact * steps).round() / steps + 0.0);
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|item| round(item, decimals)),
        Value::Object(fields) => fields.values_mut().for_each(|field| round(field, decimals)),
        _ => {}
    }
}
