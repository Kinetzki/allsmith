use allsmith_doc_model::{ShapeKind, ShapeRef};
use allsmith_kernel_proto::{BodyTopology, CurveKind, EdgeInfo, FaceInfo, SurfaceKind, Topology};
use allsmith_occt_bridge::{CurveType, EdgeData, FaceData, OcctError, SurfaceType};
use allsmith_shape_refs::names::{TurnedEdge, edge_name, mark_shared_names, mark_twins, turn};

use crate::{
    error::{Rejection, Result},
    named::NamedShape,
    state::Body,
};

/// Everything the core may know about the bodies' shapes, each with a reference to it.
pub fn describe(bodies: &[Body]) -> Result<Topology> {
    let mut turns = Vec::new();
    let described: std::result::Result<Vec<BodyTopology>, OcctError> =
        bodies.iter().map(|part| body(part, &mut turns)).collect();
    let mut bodies = described.map_err(Rejection::from)?;
    let mut references: Vec<&mut ShapeRef> = Vec::new();
    for body in &mut bodies {
        references.extend(body.faces.iter_mut().map(|face| &mut face.reference));
        references.extend(body.edges.iter_mut().map(|edge| &mut edge.reference));
    }
    mark_shared_names(&mut references);
    let edges = bodies.iter_mut().flat_map(|body| &mut body.edges).map(|edge| &mut edge.reference);
    let mut turned: Vec<TurnedEdge> = edges.zip(turns).map(|(edge, turn)| TurnedEdge { edge, turn }).collect();
    mark_twins(&mut turned);
    Ok(Topology { bodies })
}

/// Adds the turn of each edge to `turns`.
fn body(body: &Body, turns: &mut Vec<String>) -> std::result::Result<BodyTopology, OcctError> {
    let NamedShape { shape, names } = &body.solid;
    let measures = shape.measure()?;
    let edges = shape.edges()?;
    turns.extend(edges.iter().map(|data| turn_of_edge(data, names)));
    Ok(BodyTopology {
        body: body.id,
        volume: measures.volume,
        area: measures.area,
        center: measures.center,
        bounds_min: measures.bounds_min,
        bounds_max: measures.bounds_max,
        faces: shape.faces()?.iter().zip(names.iter()).map(|(data, name)| face(data, name, names)).collect(),
        edges: edges.iter().map(|data| edge(data, names)).collect(),
    })
}

fn face(data: &FaceData, name: &str, names: &[String]) -> FaceInfo {
    FaceInfo {
        reference: reference(ShapeKind::Face, name.to_owned(), &data.neighbors, names),
        surface: match data.surface {
            SurfaceType::Plane => SurfaceKind::Plane,
            SurfaceType::Cylinder => SurfaceKind::Cylinder,
            SurfaceType::Cone => SurfaceKind::Cone,
            SurfaceType::Sphere => SurfaceKind::Sphere,
            SurfaceType::Torus => SurfaceKind::Torus,
            _ => SurfaceKind::Other,
        },
        origin: data.origin,
        direction: data.direction,
        x_direction: data.x_direction,
        area: data.area,
        radius: (data.radius > 0.0).then_some(data.radius),
    }
}

fn edge(data: &EdgeData, names: &[String]) -> EdgeInfo {
    // The faces at an edge's ends count as neighbours too. Its two sides are already in the
    // name, so only the ends can tell apart the pieces of an edge that was split.
    let around: Vec<u32> = data.sides.iter().chain(&data.at_start).chain(&data.at_end).copied().collect();
    EdgeInfo {
        reference: reference(ShapeKind::Edge, name_of_edge(data, names), &around, names),
        curve: match data.curve {
            CurveType::Line => CurveKind::Line,
            CurveType::Circle => CurveKind::Circle,
            _ => CurveKind::Other,
        },
        start: data.start,
        end: data.end,
        origin: data.origin,
        direction: data.direction,
        x_direction: data.x_direction,
        length: data.length,
        radius: (data.radius > 0.0).then_some(data.radius),
    }
}

fn name_of_edge(data: &EdgeData, names: &[String]) -> String {
    let [left, right] = sides(data, names);
    edge_name(left, right)
}

fn turn_of_edge(data: &EdgeData, names: &[String]) -> String {
    let [left, right] = sides(data, names);
    let named = |faces: &[u32]| -> Vec<&str> { faces.iter().map(|face| names[*face as usize].as_str()).collect() };
    turn(left, right, &named(&data.at_start), &named(&data.at_end))
}

/// The names of the faces on the left and right. An edge inside a single face has that face on
/// both sides. Where solids touch at an edge there is no left and right, but still one order.
fn sides<'a>(data: &EdgeData, names: &'a [String]) -> [&'a str; 2] {
    let mut sides: Vec<&str> = data.sides.iter().map(|face| names[*face as usize].as_str()).collect();
    if sides.len() > 2 {
        sides.sort_unstable();
    }
    [sides.first(), sides.last()].map(|side| side.copied().unwrap_or_default())
}

fn reference(kind: ShapeKind, name: String, around: &[u32], names: &[String]) -> ShapeRef {
    let mut neighbors: Vec<String> = around.iter().map(|face| names[*face as usize].clone()).collect();
    // Another piece of the same face is no neighbour worth naming, and the mark for a shared
    // name is added once all bodies are known.
    neighbors.retain(|neighbor| *neighbor != name);
    neighbors.sort_unstable();
    neighbors.dedup();
    ShapeRef { kind, name, neighbors }
}
