//! Lets a picture show what is inside: without some instances, and cut open.

use allsmith_doc_model::{Instance, InstanceId};
use allsmith_mesh_data::SceneBody;
use allsmith_renderer::{Section, ViewSpec};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{errors, tool::Outcome};

/// A cut has to take more than this from a model and leave more than this of it, in mm.
const THINNEST_SLICE: f64 = 0.01;

#[derive(Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Cut {
    /// The axis that the cut goes across.
    axis: Axis,
    /// Where on this axis, in mm in the coordinates of the model.
    at: f64,
}

#[derive(Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Axis {
    X,
    Y,
    Z,
}

/// Takes the instances in `hide` out of the picture of an assembly, or all that are not in `only`.
pub fn leave_out(
    scene: &mut Vec<SceneBody>,
    instances: &[Instance],
    hide: &[InstanceId],
    only: &[InstanceId],
) -> Outcome<()> {
    if !hide.is_empty() && !only.is_empty() {
        return Err(errors::invalid("use either hide or only, not both"));
    }
    let is_missing = |id: &&InstanceId| instances.iter().all(|instance| instance.id != **id);
    if let Some(missing) = hide.iter().chain(only).find(is_missing) {
        return Err(errors::error("NOT_FOUND", format!("the assembly has no instance {missing}")));
    }
    let beginnings: Vec<String> = hide.iter().chain(only).map(|id| format!("{id}/")).collect();
    let is_named = |body: &SceneBody| beginnings.iter().any(|beginning| body.id.starts_with(beginning));
    scene.retain(|body| is_named(body) != only.is_empty());
    Ok(())
}

impl Cut {
    /// Takes away the half of the model that is nearer to the viewer.
    pub fn section(self, scene: &[SceneBody], view: &ViewSpec) -> Outcome<Section> {
        let (axis, name) = match self.axis {
            Axis::X => (0, "x"),
            Axis::Y => (1, "y"),
            Axis::Z => (2, "z"),
        };
        let sight = view.direction();
        let length = sight.iter().map(|part| part * part).sum::<f32>().sqrt();
        if sight[axis].abs() < 1e-3 * length {
            return Err(errors::invalid(format!(
                "section: from there a cut across {name} is seen from its edge only. Look along {name} or at an \
                 angle, or cut across another axis"
            )));
        }
        let Some([start, end]) = reach(scene, axis) else {
            return Err(errors::invalid("section: there is no body to cut"));
        };
        if self.at < start + THINNEST_SLICE || self.at > end - THINNEST_SLICE {
            let [at, start, end] = [self.at, start, end].map(|place| (place * 100.0).round() / 100.0 + 0.0);
            return Err(errors::invalid(format!(
                "section: a cut at {at} mm misses what is shown, which goes from {start} to {end} mm along {name}"
            )));
        }
        let mut normal = [0.0; 3];
        normal[axis] = -sight[axis].signum();
        Ok(Section { normal, distance: normal[axis] * self.at as f32 })
    }
}

/// Where the bodies begin and end along an axis.
fn reach(scene: &[SceneBody], axis: usize) -> Option<[f64; 2]> {
    let places = scene.iter().flat_map(|body| {
        let [x, y, z, start] = [0, 4, 8, 12].map(|column| f64::from(body.transform[column + axis]));
        let points = body.shape.mesh().positions.as_chunks::<3>().0;
        points.iter().map(move |point| {
            let [a, b, c] = point.map(f64::from);
            x * a + y * b + z * c + start
        })
    });
    places.map(|place| [place; 2]).reduce(|[start, end], [place, _]| [start.min(place), end.max(place)])
}
