//! Translates between JavaScript values and renderer types.

use allsmith_mesh_data::{SceneBody, decode_scene};
use allsmith_renderer::{Pick, PickKind, Projection, StandardView};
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

pub fn bodies(bytes: &[u8]) -> Result<Vec<SceneBody>, JsError> {
    Ok(decode_scene(bytes)?)
}

pub fn vector(values: &[f32]) -> Result<[f32; 3], JsError> {
    values.try_into().map_err(|_| JsError::new("a vector needs exactly 3 numbers"))
}

pub fn pick_to_js(pick: &Pick) -> Result<JsValue, JsValue> {
    let kind = match pick.kind {
        PickKind::Face => "face",
        PickKind::Edge => "edge",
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
        _ => None,
    };
    let index =
        field("index").as_f64().filter(|index| index.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(index));
    match (field("body").as_string(), kind, index) {
        (Some(body), Some(kind), Some(index)) => Ok(Pick { body, kind, index: index as u32 }),
        _ => Err(JsError::new("a pick needs a body, a kind of \"face\" or \"edge\", and an index")),
    }
}
