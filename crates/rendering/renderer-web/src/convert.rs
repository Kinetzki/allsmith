//! Translates between JavaScript values and renderer types.

use allsmith_mesh_data::{SceneBody, decode_scene};
use allsmith_renderer::{Backend, Guide, Pick, PickKind, Projection, Section, StandardView, Viewport};
use js_sys::{Object, Reflect};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(typescript_custom_section)]
const PICK: &str = r#"
/** A face or edge of a body. `index` counts within the body's mesh faces or edges. */
export interface Pick {
  body: string;
  kind: "face" | "edge";
  index: number;
}

/** What can be highlighted: a face, an edge, or all faces of a body, whose `index` is 0. */
export type Highlight = Pick | { body: string; kind: "body"; index: number };
"#;

#[wasm_bindgen]
pub enum ViewName {
    Front = "front",
    Back = "back",
    Left = "left",
    Right = "right",
    Top = "top",
    Bottom = "bottom",
    Isometric = "isometric",
}

#[wasm_bindgen]
pub enum ProjectionName {
    Orthographic = "orthographic",
    Perspective = "perspective",
}

pub fn backend_name(backend: Backend) -> String {
    match backend {
        Backend::WebGpu => "webgpu",
        Backend::WebGl2 => "webgl2",
    }
    .to_owned()
}

pub fn standard_view(name: ViewName) -> Result<StandardView, JsError> {
    Ok(match name {
        ViewName::Front => StandardView::Front,
        ViewName::Back => StandardView::Back,
        ViewName::Left => StandardView::Left,
        ViewName::Right => StandardView::Right,
        ViewName::Top => StandardView::Top,
        ViewName::Bottom => StandardView::Bottom,
        ViewName::Isometric => StandardView::Isometric,
        _ => return Err(JsError::new("unknown standard view")),
    })
}

pub fn projection(name: ProjectionName) -> Result<Projection, JsError> {
    Ok(match name {
        ProjectionName::Orthographic => Projection::Orthographic,
        ProjectionName::Perspective => Projection::Perspective,
        _ => return Err(JsError::new("unknown projection")),
    })
}

/// Takes the shapes that are missing in the buffer from the view that the bodies are for.
pub fn bodies(bytes: &[u8], viewport: &Viewport) -> Result<Vec<SceneBody>, JsError> {
    Ok(decode_scene(bytes, |key| viewport.shape(key))?)
}

pub fn vector(values: &[f32]) -> Result<[f32; 3], JsError> {
    values.try_into().map_err(|_| JsError::new("a vector needs exactly 3 numbers"))
}

/// Three numbers for the normal, and one for the distance along it.
pub fn section(plane: Vec<f32>) -> Result<Section, JsError> {
    let numbers: Result<[f32; 4], _> = plane.try_into();
    let [x, y, z, distance] = numbers.map_err(|_| JsError::new("a section needs exactly 4 numbers"))?;
    Ok(Section { normal: [x, y, z], distance })
}

/// `counts` says how many of the strokes have each of the colours.
pub fn guides(colors: &[u8], counts: &[u32], strokes: &[f32]) -> Result<Vec<Guide>, JsError> {
    let misfit = || JsError::new("guides need 4 bytes for each colour, a count for it, and 5 numbers for each stroke");
    let ((colors, []), (mut strokes, [])) = (colors.as_chunks::<4>(), strokes.as_chunks::<5>()) else {
        return Err(misfit());
    };
    if colors.len() != counts.len() {
        return Err(misfit());
    }
    let mut guides = Vec::with_capacity(counts.len());
    for (color, count) in colors.iter().zip(counts) {
        let (own, others) = strokes.split_at_checked(*count as usize).ok_or_else(misfit)?;
        guides.push(Guide { color: *color, strokes: own.to_vec() });
        strokes = others;
    }
    if strokes.is_empty() { Ok(guides) } else { Err(misfit()) }
}

pub fn pick_to_js(pick: &Pick) -> Result<JsValue, JsValue> {
    let kind = match pick.kind {
        PickKind::Face => "face",
        PickKind::Edge => "edge",
        PickKind::Body => "body",
    };
    let object = Object::new();
    Reflect::set(&object, &"body".into(), &pick.body.as_str().into())?;
    Reflect::set(&object, &"kind".into(), &kind.into())?;
    Reflect::set(&object, &"index".into(), &pick.index.into())?;
    Ok(object.into())
}

pub fn pick_from_js(value: &JsValue) -> Result<Pick, JsError> {
    let field = |name: &str| Reflect::get(value, &name.into()).unwrap_or(JsValue::UNDEFINED);
    let kind = match field("kind").as_string().as_deref() {
        Some("face") => Some(PickKind::Face),
        Some("edge") => Some(PickKind::Edge),
        Some("body") => Some(PickKind::Body),
        _ => None,
    };
    let index =
        field("index").as_f64().filter(|index| index.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(index));
    match (field("body").as_string(), kind, index) {
        (Some(body), Some(kind), Some(index)) => Ok(Pick { body, kind, index: index as u32 }),
        _ => Err(JsError::new("a pick needs a body, a kind of \"face\", \"edge\" or \"body\", and an index")),
    }
}
