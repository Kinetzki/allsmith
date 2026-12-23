use allsmith_doc_model::{ModelRef, Point3};
use allsmith_renderer::{Projection, StandardView, ViewSpec};
use base64::{Engine, engine::general_purpose::STANDARD};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    AgentTools, ToolOutput, errors,
    tool::{Outcome, Tool},
};

const RENDER_VIEW: &str = "\
Returns a PNG picture of a part or assembly as it is now. Use it to check that the model looks right.

`from` selects a standard view that shows everything: isometric (default), front (looking along +Y), back, left, right, \
top, bottom. For a detail use `camera` instead: `eye` is where you look from, `target` what you look at, in model \
coordinates. A part without bodies gives an empty picture.

Example: render_view {model: {type: \"part\", id: \"<uuid>\"}, from: \"top\"}";

/// A thousand times the size a model may have.
const MAX_COORDINATE: f64 = 1e9;
const DEFAULT_SIZE: (u32, u32) = (1024, 768);

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct RenderView {
    model: ModelRef,
    from: Option<Side>,
    camera: Option<Camera>,
    /// Shows distant parts smaller. Off when left out, so parallel edges stay parallel.
    #[serde(default)]
    perspective: bool,
    /// Pixels, 1 to 4096. 1024 when left out.
    width: Option<u32>,
    /// Pixels, 1 to 4096. 768 when left out.
    height: Option<u32>,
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

pub fn tools() -> Vec<Tool> {
    vec![Tool::app("render_view", RENDER_VIEW, render_view).read_only()]
}

fn render_view(tools: &AgentTools, arguments: RenderView) -> Outcome<ToolOutput> {
    let view = view(&arguments)?;
    let scene = match arguments.model {
        ModelRef::Part(id) => tools.session().part_scene(id)?,
        ModelRef::Assembly(id) => tools.session().assembly_scene(id)?,
    };
    let (width, height) = (arguments.width.unwrap_or(DEFAULT_SIZE.0), arguments.height.unwrap_or(DEFAULT_SIZE.1));
    let png = tools.renderer().render_png(&scene, &view, width, height).map_err(errors::from_render)?;
    Ok(ToolOutput::Image { png_base64: STANDARD.encode(png) })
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
