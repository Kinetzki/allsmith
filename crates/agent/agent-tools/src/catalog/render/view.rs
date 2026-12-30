use allsmith_doc_model::{AssemblyId, BoardId, InstanceId, PartId, Point3};
use allsmith_mesh_data::SceneBody;
use allsmith_renderer::{Projection, StandardView, ViewSpec};
use base64::{Engine, engine::general_purpose::STANDARD};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{
    inside::{Cut, leave_out},
    size,
};
use crate::{
    AgentTools, ToolOutput, errors,
    tool::{Outcome, Tool},
};

const RENDER_VIEW: &str = "\
Returns a PNG picture of a part, an assembly or a board in 3D as it is now. Use it to check that the model looks right.

`from` selects a standard view that shows everything: isometric (default), front (looking along +Y), back, left, right, \
top, bottom. For a detail use `camera` instead: `eye` is where you look from, `target` what you look at, in model \
coordinates. A part without bodies gives an empty picture.

A board is shown with its components. One without a 3D shape has a simple body, made up from its footprint: do not \
take its form for the real one, and its height only if somebody has entered it. add_shape gives it the real one from a \
STEP file. The board lies as in 2D, with its underside at z = 0, so `from: \"bottom\"` shows its back. For its layers \
use render_sheet.

`exploded` pulls an assembly apart in the picture, from 0 (put together) to 1 (fully apart). The parts leave in the \
order in which they lie on each other, each board with all that is on it. So the picture shows what is inside and how \
it goes together. The project stays as it is: take no distances between parts from such a picture.

`hide` leaves instances of an assembly out, `only` leaves out all others. `section` cuts the model open: across \
`axis`, `at` a place on it in mm. The half that is nearer to you is taken away, so \"y\" goes with `from: \"front\"` \
or \"back\", \"x\" with \"left\" or \"right\", \"z\" with \"top\" or \"bottom\", and each of them with isometric. Bodies \
that are cut are filled there in a darker colour of their own. What the user sees does not change.

Examples:
render_view {model: {type: \"part\", id: \"<uuid>\"}, from: \"top\"}
render_view {model: {type: \"assembly\", id: \"<uuid>\"}, exploded: 1}
render_view {model: {type: \"part\", id: \"<uuid>\"}, from: \"front\", section: {axis: \"y\", at: 10}}
render_view {model: {type: \"board\", id: \"<uuid>\"}}";

/// A thousand times the size a model may have.
const MAX_COORDINATE: f64 = 1e9;

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct RenderView {
    model: Model,
    from: Option<Side>,
    camera: Option<Camera>,
    /// Only for an assembly: how far it is pulled apart, from 0 to 1. 0 when left out.
    #[serde(default)]
    exploded: f64,
    /// Only for an assembly: ids of the instances that the picture leaves out.
    #[serde(default)]
    hide: Vec<InstanceId>,
    /// Only for an assembly: ids of the instances that the picture shows, without all others.
    #[serde(default)]
    only: Vec<InstanceId>,
    /// Cuts the model open. Whole when left out.
    section: Option<Cut>,
    /// Shows distant parts smaller. Off when left out, so parallel edges stay parallel.
    #[serde(default)]
    perspective: bool,
    /// Pixels, 1 to 4096. 1024 when left out.
    width: Option<u32>,
    /// Pixels, 1 to 4096. 768 when left out.
    height: Option<u32>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", content = "id", rename_all = "snake_case")]
enum Model {
    Part(PartId),
    Assembly(AssemblyId),
    Board(BoardId),
}

#[derive(Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Side {
    Isometric,
    Front,
    Back,
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Camera {
    eye: Point3,
    target: Point3,
    /// What points up in the picture. +Z when left out. Needed when looking straight up or down.
    up: Option<Point3>,
}

impl From<Side> for StandardView {
    fn from(side: Side) -> Self {
        match side {
            Side::Isometric => Self::Isometric,
            Side::Front => Self::Front,
            Side::Back => Self::Back,
            Side::Left => Self::Left,
            Side::Right => Self::Right,
            Side::Top => Self::Top,
            Side::Bottom => Self::Bottom,
        }
    }
}

pub fn tool() -> Tool {
    Tool::app("render_view", RENDER_VIEW, render_view).read_only()
}

fn render_view(tools: &AgentTools, arguments: RenderView) -> Outcome<ToolOutput> {
    let view = view(&arguments)?;
    let scene = scene(tools, &arguments)?;
    let section = arguments.section.map(|cut| cut.section(&scene, &view)).transpose()?;
    let (width, height) = size(arguments.width, arguments.height);
    let png = tools.renderer().render_png(&scene, &view, section, width, height).map_err(errors::from_render)?;
    Ok(ToolOutput::Image { png_base64: STANDARD.encode(png) })
}

fn scene(tools: &AgentTools, arguments: &RenderView) -> Outcome<Vec<SceneBody>> {
    let RenderView { model, exploded, hide, only, .. } = arguments;
    let project = tools.session().view();
    match *model {
        Model::Assembly(id) => {
            let mut scene = project.exploded_scene(id, *exploded)?;
            let snapshot = project.snapshot();
            let instances = snapshot.project.assembly(id).map_or(&[][..], |assembly| &assembly.instances);
            leave_out(&mut scene, instances, hide, only)?;
            Ok(scene)
        }
        _ if *exploded != 0.0 => Err(errors::invalid("exploded: only an assembly can be pulled apart")),
        _ if !(hide.is_empty() && only.is_empty()) => {
            Err(errors::invalid("hide and only: only an assembly has instances that can be left out"))
        }
        Model::Part(id) => Ok(project.part_scene(id)?),
        Model::Board(id) => Ok(project.loaded_board_scene(id)?),
    }
}

fn view(arguments: &RenderView) -> Outcome<ViewSpec> {
    let projection = if arguments.perspective { Projection::Perspective } else { Projection::Orthographic };
    match (arguments.from, arguments.camera) {
        (Some(_), Some(_)) => Err(errors::invalid("use either from or camera, not both")),
        (from, None) => Ok(ViewSpec::Fit { from: from.unwrap_or(Side::Isometric).into(), projection }),
        (None, Some(Camera { eye, target, up })) => {
            let up = up.unwrap_or([0.0, 0.0, 1.0]);
            let sight = [target[0] - eye[0], target[1] - eye[1], target[2] - eye[2]];
            if !cross(sight, up) {
                return Err(errors::invalid(
                    "camera: eye and target must differ, and up must not point along the line between them",
                ));
            }
            if [eye, target, up].iter().flatten().any(|part| part.abs() > MAX_COORDINATE) {
                return Err(errors::invalid(format!("camera: coordinates may not go beyond {MAX_COORDINATE} mm")));
            }
            let narrow = |point: Point3| point.map(|part| part as f32);
            Ok(ViewSpec::Look { eye: narrow(eye), target: narrow(target), up: narrow(up), projection })
        }
    }
}

/// Whether two directions differ. Not when either is zero, too large or not a number.
fn cross(a: Point3, b: Point3) -> bool {
    let normal = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let length = |v: Point3| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let sine = length(normal) / (length(a) * length(b));
    sine > 1e-6
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::arguments::parse;

    fn chosen(mut more: serde_json::Value) -> Outcome<ViewSpec> {
        more["model"] = json!({ "type": "part", "id": "00000000-0000-0000-0000-000000000001" });
        view(&parse(more)?)
    }

    #[test]
    fn t_tools_05_views_are_chosen_from_the_arguments() {
        let orthographic = Projection::Orthographic;
        assert_eq!(
            chosen(json!({})).unwrap(),
            ViewSpec::Fit { from: StandardView::Isometric, projection: orthographic }
        );
        assert_eq!(
            chosen(json!({ "from": "top", "perspective": true })).unwrap(),
            ViewSpec::Fit { from: StandardView::Top, projection: Projection::Perspective }
        );
        assert_eq!(
            chosen(json!({ "camera": { "eye": [10, 0, 5], "target": [0, 0, 5] } })).unwrap(),
            ViewSpec::Look {
                eye: [10.0, 0.0, 5.0],
                target: [0.0, 0.0, 5.0],
                up: [0.0, 0.0, 1.0],
                projection: orthographic
            }
        );
        for refused in [
            json!({ "from": "top", "camera": { "eye": [1, 0, 0], "target": [0, 0, 0] } }),
            json!({ "camera": { "eye": [1, 0, 0], "target": [1, 0, 0] } }),
            json!({ "camera": { "eye": [0, 0, 9], "target": [0, 0, 0] } }),
            json!({ "camera": { "eye": [1e300, 0, 0], "target": [0, 0, 0] } }),
            json!({ "camera": { "eye": [1e39, 0, 0], "target": [0, 0, 0] } }),
        ] {
            assert_eq!(chosen(refused).unwrap_err().code, "INVALID_ARGS");
        }
    }
}
