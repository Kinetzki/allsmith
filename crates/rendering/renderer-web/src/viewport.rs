use std::{cell::RefCell, rc::Rc};

use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

use crate::{
    convert::{
        ProjectionName, ViewName, backend_name, bodies, pick_from_js, pick_to_js, projection, section, standard_view,
        vector,
    },
    host::Host,
};

/// A canvas that shows a scene. Positions are CSS pixels from the canvas's top left corner.
#[wasm_bindgen]
pub struct Viewport {
    host: Rc<RefCell<Host<allsmith_renderer::Viewport>>>,
}

#[wasm_bindgen]
impl Viewport {
    /// Uses WebGPU, or WebGL2 where that is missing. Rejects when neither works. Calls `redraw` when a frame
    /// is due that nobody asked for, because the graphics device was replaced or has failed.
    pub async fn create(
        canvas: HtmlCanvasElement,
        #[wasm_bindgen(unchecked_param_type = "() => void")] redraw: js_sys::Function,
    ) -> Result<Viewport, JsError> {
        Ok(Self { host: Host::open(canvas, redraw).await? })
    }

    #[wasm_bindgen(getter, unchecked_return_type = "\"webgpu\" | \"webgl2\"")]
    pub fn backend(&self) -> String {
        backend_name(self.host.borrow().backend)
    }

    /// Replaces every body and keeps the camera. Throws and changes nothing when the buffer or a mesh is damaged, or
    /// when a shape is neither in the buffer nor that of a body on screen.
    #[wasm_bindgen(js_name = setScene)]
    pub fn set_scene(&self, bytes: &[u8]) -> Result<(), JsError> {
        let viewport = &mut self.host.borrow_mut().viewport;
        Ok(viewport.set_scene(bodies(bytes, viewport)?)?)
    }

    /// Adds bodies, or replaces those with the same id and drops highlights on them. Throws like `setScene`. When
    /// bodies are to be removed as well, update first: a new body can refer to the shape of one that is about to go.
    #[wasm_bindgen(js_name = updateBodies)]
    pub fn update_bodies(&self, bytes: &[u8]) -> Result<(), JsError> {
        let viewport = &mut self.host.borrow_mut().viewport;
        Ok(viewport.update_bodies(bodies(bytes, viewport)?)?)
    }

    /// Forgets the shape of the body, too, unless another body has it.
    #[wasm_bindgen(js_name = removeBody)]
    pub fn remove_body(&self, id: &str) {
        self.host.borrow_mut().viewport.remove_body(id);
    }

    /// Says where bodies go when the scene is pulled apart, in place of what was said before. A way has three numbers
    /// in `ways` and holds for every body whose id begins like its beginning.
    #[wasm_bindgen(js_name = setWays)]
    pub fn set_ways(&self, beginnings: Vec<String>, ways: &[f32]) -> Result<(), JsError> {
        let (ways, rest) = ways.as_chunks::<3>();
        if !rest.is_empty() || ways.len() != beginnings.len() {
            return Err(JsError::new("every beginning needs a way of 3 numbers"));
        }
        let ways = beginnings.into_iter().zip(ways.iter().copied()).collect();
        Ok(self.host.borrow_mut().viewport.set_ways(ways)?)
    }

    /// Shows the bodies this far along their ways, from 0 for put together to 1 for fully apart.
    pub fn explode(&self, share: f64) {
        self.host.borrow_mut().viewport.explode(share);
    }

    /// Hides the bodies whose ids begin like these, also those that come later, and shows all others.
    #[wasm_bindgen(js_name = setHidden)]
    pub fn set_hidden(&self, beginnings: Vec<String>) {
        self.host.borrow_mut().viewport.set_hidden(beginnings);
    }

    /// Cuts the view open until the next call, or closes it without a `plane`. That has three numbers for its normal
    /// and one for its distance from the origin along it. What lies where the normal points to is not shown. Throws
    /// and changes nothing for any other numbers.
    #[wasm_bindgen(js_name = setSection)]
    pub fn set_section(&self, plane: Option<Vec<f32>>) -> Result<(), JsError> {
        let section = plane.map(section).transpose()?;
        Ok(self.host.borrow_mut().viewport.set_section(section)?)
    }

    /// The smallest and the largest corner of all that is not hidden, whether it is cut away or not.
    pub fn extent(&self) -> Option<Box<[f64]>> {
        self.host.borrow().viewport.extent().map(|corners| corners.as_flattened().into())
    }

    pub fn resize(
        &self,
        #[wasm_bindgen(js_name = cssWidth)] css_width: f64,
        #[wasm_bindgen(js_name = cssHeight)] css_height: f64,
        #[wasm_bindgen(js_name = pixelRatio)] pixel_ratio: f64,
    ) {
        self.host.borrow_mut().viewport.resize(css_width, css_height, pixel_ratio);
    }

    pub fn orbit(&self, dx: f64, dy: f64) {
        self.host.borrow_mut().viewport.orbit(dx, dy);
    }

    pub fn pan(&self, dx: f64, dy: f64) {
        self.host.borrow_mut().viewport.pan(dx, dy);
    }

    /// Enlarges the picture `factor` times (below 1 shrinks it) and keeps the point at (x, y) in place.
    pub fn zoom(&self, factor: f64, x: f64, y: f64) {
        self.host.borrow_mut().viewport.zoom(factor, x, y);
    }

    /// Looks from a named direction at the whole scene.
    #[wasm_bindgen(js_name = setStandardView)]
    pub fn set_standard_view(&self, name: ViewName) -> Result<(), JsError> {
        self.host.borrow_mut().viewport.set_standard_view(standard_view(name)?);
        Ok(())
    }

    #[wasm_bindgen(js_name = setProjection)]
    pub fn set_projection(&self, kind: ProjectionName) -> Result<(), JsError> {
        self.host.borrow_mut().viewport.set_projection(projection(kind)?);
        Ok(())
    }

    /// Shows the whole scene without turning.
    pub fn fit(&self) {
        self.host.borrow_mut().viewport.fit();
    }

    /// Where the viewer stands. Only `setCamera` knows what the numbers mean.
    pub fn camera(&self) -> Box<[f64]> {
        self.host.borrow().viewport.camera().into()
    }

    /// Goes back to where a view stood when it was asked for its `camera`. Throws and changes nothing for any other
    /// numbers.
    #[wasm_bindgen(js_name = setCamera)]
    pub fn set_camera(&self, camera: &[f64]) -> Result<(), JsError> {
        Ok(self.host.borrow_mut().viewport.set_camera(camera)?)
    }

    /// Faces the front of a plane, with its origin in the middle, at the current scale.
    #[wasm_bindgen(js_name = lookAtPlane)]
    pub fn look_at_plane(&self, origin: &[f32], normal: &[f32], up: &[f32]) -> Result<(), JsError> {
        self.host.borrow_mut().viewport.look_at_plane(vector(origin)?, vector(normal)?, vector(up)?);
        Ok(())
    }

    #[wasm_bindgen(unchecked_return_type = "Pick | undefined")]
    pub fn pick(&self, x: f64, y: f64) -> Result<JsValue, JsValue> {
        self.host.borrow().viewport.pick(x, y).map_or(Ok(JsValue::UNDEFINED), |pick| pick_to_js(&pick))
    }

    /// Replaces the highlight. What is not in the scene is not drawn.
    #[wasm_bindgen(js_name = setHighlight)]
    pub fn set_highlight(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Highlight | undefined")] hover: JsValue,
        #[wasm_bindgen(unchecked_param_type = "Highlight[]")] selected: Vec<JsValue>,
    ) -> Result<(), JsError> {
        let hover = if hover.is_undefined() || hover.is_null() { None } else { Some(pick_from_js(&hover)?) };
        let selected = selected.iter().map(pick_from_js).collect::<Result<_, _>>()?;
        self.host.borrow_mut().viewport.set_highlight(hover, selected);
        Ok(())
    }

    /// Column-major matrix from model millimetres to clip space, for overlays. Depth runs from 0 (near) to 1 (far).
    #[wasm_bindgen(js_name = viewProjection)]
    pub fn view_projection(&self) -> Box<[f32]> {
        self.host.borrow().viewport.view_projection().into()
    }

    /// Draws one frame. Does nothing while a lost graphics device is being replaced. Once drawing has failed,
    /// this and every later call throws, and only a new viewport helps.
    pub fn render(&self) -> Result<(), JsError> {
        Ok(self.host.borrow_mut().draw()?)
    }
}
