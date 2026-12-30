//! Reading the documents.

use allsmith_doc_model::{Assembly, AssemblyId, Drawing, DrawingId, Feature, FeatureId, FeatureKind, Part, PartId};
use allsmith_session::{PartState, ProjectView, Snapshot};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::looks::with_look;
use crate::{
    changes::{problems, to_json},
    errors, pages,
    tool::{Outcome, Tool},
};

const GET_MODEL: &str = "\
Shows what the project contains and its current `revision`. Call it before the first change and after STALE_REVISION.

Without `item` it returns a short overview: id, name and size of every part, assembly, drawing, circuit and board, the \
named `numbers` of edit_numbers, and `problems`: every feature, joint and instance that is broken, with the reason. `left_out_of_export` stands at parts \
and boards that choose_for_export has left out.

With `item` it returns one of them in full. For circuits and boards use get_circuit and get_board.
- part: its `color` and `material` of set_look, and its features in build order with all parameters (`kind`), their `status` (ok, failed with a reason, skipped because \
an earlier feature failed, or off `because_of` a feature that edit_feature has switched off) and its bodies. `formulas` stand at features with numbers that follow one. For sketches, `solved` holds the real positions of points and radii \
of circles after the constraints were applied, by entity id, and the `plane` in the model that they are measured on. \
`status.under_constrained` lists entities that can still move, which is allowed. `status.remark` tells what is odd \
about a feature that works. A large part shows only how much its largest sketches hold, and they are `shortened`. With \
`sketch` beside `item` you get the `items` of one sketch, first its entities and then its constraints. A long list goes \
on with `start` set to the `next_start` of the reply.
- assembly: its instances and joints, and the solved `placements` by instance id.
- drawing: its sheet, views and dimensions. get_drawing adds the measured values.

Example: get_model {item: {type: \"part\", id: \"<uuid>\"}}";

/// A part, assembly or drawing.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", content = "id", rename_all = "snake_case")]
pub enum ItemRef {
    Part(PartId),
    Assembly(AssemblyId),
    Drawing(DrawingId),
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct GetModel {
    /// Shows this one in full. Leave it out for the overview.
    item: Option<ItemRef>,
    /// Shows only this sketch of the part that `item` names.
    sketch: Option<FeatureId>,
    /// Where the list of `sketch` goes on.
    start: Option<usize>,
}

pub fn tools() -> Vec<Tool> {
    vec![Tool::reading("get_model", GET_MODEL, get_model)]
}

fn get_model(view: &ProjectView<'_>, arguments: GetModel) -> Outcome {
    let snapshot = view.snapshot();
    let missing = |what: &str| errors::error("NOT_FOUND", format!("this {what} does not exist"));
    let project = &snapshot.project;
    let GetModel { item, sketch, start } = arguments;
    if let Some(sketch) = sketch {
        let Some(ItemRef::Part(id)) = item else {
            return Err(errors::invalid("sketch: name the part that it belongs to as `item`"));
        };
        let part = project.part(id).ok_or_else(|| missing("part"))?;
        let step = part.features.iter().find(|step| step.id == sketch).ok_or_else(|| missing("sketch"))?;
        return one_sketch(&snapshot, part, step, start.unwrap_or_default());
    }
    if start.is_some() {
        return Err(errors::invalid("start: goes with `sketch`, everything else is shown at once"));
    }
    match item {
        None => overview(&snapshot),
        Some(ItemRef::Part(id)) => part(&snapshot, project.part(id).ok_or_else(|| missing("part"))?),
        Some(ItemRef::Assembly(id)) => assembly(&snapshot, project.assembly(id).ok_or_else(|| missing("assembly"))?),
        Some(ItemRef::Drawing(id)) => drawing(&snapshot, project.drawing(id).ok_or_else(|| missing("drawing"))?),
    }
}

fn overview(snapshot: &Snapshot) -> Outcome {
    let project = &snapshot.project;
    let bodies = |part: &Part| snapshot.parts.get(&part.id).map_or(0, |state| state.bodies.len());
    let parts = project.parts.iter().map(|part| {
        let (features, bodies) = (part.features.len(), bodies(part));
        let shown = json!({ "id": part.id, "name": part.name, "features": features, "bodies": bodies });
        with_look(part, with_choice(part.left_out_of_export, shown))
    });
    let assemblies = project.assemblies.iter().map(|assembly| {
        let (instances, joints) = (assembly.instances.len(), assembly.joints.len());
        json!({ "id": assembly.id, "name": assembly.name, "instances": instances, "joints": joints })
    });
    let drawings = project.drawings.iter().map(|drawing| {
        let (views, dimensions) = (drawing.views.len(), drawing.dimensions.len());
        json!({ "id": drawing.id, "name": drawing.name, "views": views, "dimensions": dimensions })
    });
    let circuits = project.circuits.iter().map(|circuit| {
        let (pages, components) = (circuit.pages.len(), circuit.components.len());
        json!({ "id": circuit.id, "name": circuit.name, "pages": pages, "components": components })
    });
    let boards = project.boards.iter().map(|board| {
        let (placed, tracks) = (board.placements.len(), board.tracks.len());
        let shown =
            json!({ "id": board.id, "name": board.name, "circuit": board.circuit, "placed": placed, "tracks": tracks });
        with_choice(board.left_out_of_export, shown)
    });
    Ok(json!({
        "revision": snapshot.revision,
        "name": project.name,
        "numbers": project.numbers,
        "parts": parts.collect::<Vec<_>>(),
        "assemblies": assemblies.collect::<Vec<_>>(),
        "drawings": drawings.collect::<Vec<_>>(),
        "circuits": circuits.collect::<Vec<_>>(),
        "boards": boards.collect::<Vec<_>>(),
        "problems": problems(snapshot)?,
    }))
}

fn part(snapshot: &Snapshot, part: &Part) -> Outcome {
    let empty = PartState::default();
    let state = snapshot.parts.get(&part.id).unwrap_or(&empty);
    let features = part.features.iter().map(|feature| {
        let mut shown = json!({
            "id": feature.id,
            "name": feature.name,
            "status": state.features.get(&feature.id),
            "kind": feature.kind,
        });
        if !feature.formulas.is_empty() {
            shown["formulas"] = json!(feature.formulas);
        }
        if let FeatureKind::Sketch { .. } = feature.kind {
            shown["solved"] = json!({
                "points": state.sketch_points.get(&feature.id),
                "radii": state.sketch_radii.get(&feature.id),
                "plane": state.sketch_planes.get(&feature.id),
            });
        }
        shown
    });
    let mut features: Vec<_> = features.collect();
    let shown = json!({
        "revision": snapshot.revision,
        "id": part.id,
        "name": part.name,
        "bodies": state.bodies,
    });
    let mut shown = with_look(part, with_choice(part.left_out_of_export, shown));
    shorten(&mut features, pages::room(&shown));
    shown["features"] = Value::Array(features);
    Ok(shown)
}

/// Drawings from other programs have thousands of points. The largest sketches show only how much they hold, until
/// the rest fits (A166).
fn shorten(features: &mut [Value], room: usize) {
    let sizes = features.iter().map(|shown| shown.to_string().len());
    let mut sizes: Vec<_> = sizes.enumerate().map(|(index, size)| (size, index)).collect();
    sizes.sort_unstable();
    let mut total: usize = sizes.iter().map(|(size, _)| size).sum();
    while total > room
        && let Some((size, index)) = sizes.pop()
    {
        let shown = &mut features[index];
        if shown["kind"]["type"] != "sketch" {
            continue;
        }
        let count = |list: &mut Value| *list = json!({ "total": list.as_array().map_or(0, Vec::len) });
        count(&mut shown["kind"]["sketch"]["entities"]);
        count(&mut shown["kind"]["sketch"]["constraints"]);
        if let Some(points) = shown["status"].get_mut("under_constrained") {
            count(points);
        }
        shown["solved"] = json!({ "plane": shown["solved"]["plane"] });
        shown["shortened"] = json!(true);
        total -= size.saturating_sub(shown.to_string().len());
    }
}

/// In pages: its entities where the constraints have put them, and then the constraints.
fn one_sketch(snapshot: &Snapshot, part: &Part, step: &Feature, start: usize) -> Outcome {
    let FeatureKind::Sketch { sketch } = &step.kind else {
        return Err(errors::invalid("sketch: must name a sketch feature"));
    };
    let state = snapshot.parts.get(&part.id);
    let points = state.and_then(|state| state.sketch_points.get(&step.id));
    let radii = state.and_then(|state| state.sketch_radii.get(&step.id));
    let entities = sketch.entities.iter().map(|entity| {
        let mut shown = to_json(entity)?;
        if let Some(at) = points.and_then(|points| points.get(&entity.id)) {
            shown["geometry"]["at"] = json!(at);
        }
        if let Some(radius) = radii.and_then(|radii| radii.get(&entity.id)) {
            shown["geometry"]["radius"] = json!(radius);
        }
        Ok(shown)
    });
    let items = entities.chain(sketch.constraints.iter().map(to_json)).collect::<Outcome<_>>()?;
    let mut reply = json!({
        "revision": snapshot.revision,
        "part": part.id,
        "sketch": step.id,
        "name": step.name,
        "plane": sketch.plane,
    });
    pages::add(&mut reply, "items", items, start);
    Ok(reply)
}

/// Few parts and boards are left out, or nobody has chosen yet, so only those that are say something.
fn with_choice(is_left_out: bool, mut shown: Value) -> Value {
    if is_left_out {
        shown["left_out_of_export"] = json!(true);
    }
    shown
}

fn assembly(snapshot: &Snapshot, assembly: &Assembly) -> Outcome {
    let state = snapshot.assemblies.get(&assembly.id);
    let mut shown = with_revision(snapshot, to_json(assembly)?);
    shown["placements"] = json!(state.map(|state| &state.placements));
    shown["broken_joints"] = json!(state.map(|state| &state.broken_joints));
    shown["missing_instances"] = json!(state.map(|state| &state.missing_parts));
    Ok(shown)
}

fn drawing(snapshot: &Snapshot, drawing: &Drawing) -> Outcome {
    Ok(with_revision(snapshot, to_json(drawing)?))
}

fn with_revision(snapshot: &Snapshot, mut item: Value) -> Value {
    item["revision"] = json!(snapshot.revision);
    item
}
