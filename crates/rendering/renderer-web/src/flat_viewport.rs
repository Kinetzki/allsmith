use std::{cell::RefCell, rc::Rc};

use allsmith_flat_scene::SceneUpdate;
use allsmith_renderer::Pose;
use js_sys::{Array, Object};
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

use crate::{
    convert::{backend_name, guides},
    host::Host,
};

/// A canvas that shows a page or a board. Points of the canvas are CSS pixels from its top left corner, places in the
/// scene are millimetres with y pointing up.
#[wasm_bindgen]
pub struct FlatViewport {
    host: Rc<RefCell<Host<allsmith_renderer::FlatViewport>>>,
}

#[wasm_bindgen]
impl FlatViewport {
    /// Uses WebGPU, or WebGL2 where that is missing. Rejects when neither works. Calls `redraw` when a frame
    /// is due that nobody asked for, because the graphics device was replaced or has failed.
    pub async fn create(
        canvas: HtmlCanvasElement,
        #[wasm_bindgen(unchecked_param_type = "() => void")] redraw: js_sys::Function,
    ) -> Result<FlatViewport, JsError> {
        Ok(Self { host: Host::open(canvas, redraw).await? })
    }

    #[wasm_bindgen(getter, unchecked_return_type = "\"webgpu\" | \"webgl2\"")]
    pub fn backend(&self) -> String {
        backend_name(self.host.borrow().backend)
    }

    /// Shows the scene that an encoded update leads to. Only the first one, and the first after `clear`, moves the
    /// camera. Throws and changes nothing when the update is damaged or does not follow on `marks`.
    pub fn update(&self, #[wasm_bindgen(unchecked_param_type = "Uint8Array")] bytes: &[u8]) -> Result<(), JsError> {
        Ok(self.host.borrow_mut().viewport.update(SceneUpdate::decode(bytes)?)?)
    }

    /// The marks of the pieces that are here, by name. An update has to bring only the others.
    #[wasm_bindgen(unchecked_return_type = "Record<string, string>")]
    pub fn marks(&self) -> Result<Object, JsValue> {
        let marks = self.host.borrow().viewport.marks();
        let entries = marks.iter().map(|(name, mark)| Array::of2(&name.into(), &mark.to_string().into()));
        Object::from_entries(&entries.collect::<Array>())
    }

    /// Forgets the scene, what is lit, the highlight, the preview and the guides, but not the grid.
    pub fn clear(&self) {
        self.host.borrow_mut().viewport.clear();
    }

    /// Keeps the middle and the scale. A canvas without a size shows nothing. `fit` and `show` then wait until it has
    /// one.
    pub fn resize(
        &self,
        #[wasm_bindgen(js_name = cssWidth)] css_width: f64,
        #[wasm_bindgen(js_name = cssHeight)] css_height: f64,
        #[wasm_bindgen(js_name = pixelRatio)] pixel_ratio: f64,
    ) {
        self.host.borrow_mut().viewport.resize(css_width, css_height, pixel_ratio);
    }

    /// Moves the scene along with the pointer.
    pub fn pan(&self, dx: f64, dy: f64) {
        self.host.borrow_mut().viewport.pan(dx, dy);
    }

    /// Enlarges the picture `factor` times (below 1 shrinks it) and keeps the place at (x, y) where it is.
    pub fn zoom(&self, factor: f64, x: f64, y: f64) {
        self.host.borrow_mut().viewport.zoom(factor, x, y);
    }

    /// Shows the whole view of the scene.
    pub fn fit(&self) {
        self.host.borrow_mut().viewport.fit();
    }

    /// Brings a place of the scene into the middle. The scale stays, unless less than `radius` millimetres around the
    /// place would be visible. With `isClose` it also comes nearer, until not much more than that is visible.
    pub fn show(&self, x: f64, y: f64, radius: f64, #[wasm_bindgen(js_name = isClose)] is_close: bool) {
        self.host.borrow_mut().viewport.show(x, y, radius, is_close);
    }

    /// The names of the items at a point, the one that is most likely meant first. Lifted ones are not there.
    pub fn pick(&self, x: f64, y: f64) -> Vec<String> {
        self.host.borrow().viewport.pick(x, y)
    }

    /// The place in the scene at a point, as [x, y].
    pub fn position(&self, x: f64, y: f64) -> Box<[f64]> {
        self.host.borrow().viewport.position(x, y).into()
    }

    /// Replaces the highlight. Items that are not in the scene are not drawn, until an update brings them.
    #[wasm_bindgen(js_name = setHighlight)]
    pub fn set_highlight(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string | undefined")] hover: Option<String>,
        selected: Vec<String>,
    ) {
        self.host.borrow_mut().viewport.set_highlight(hover, selected);
    }

    /// Dims everything but these items, until there are none. Items that are not in the scene are left out, until an
    /// update brings them.
    #[wasm_bindgen(js_name = setLit)]
    pub fn set_lit(&self, items: Vec<String>) {
        self.host.borrow_mut().viewport.set_lit(items);
    }

    /// Shows an encoded scene above the picture, until `clearPreview`. Replaces the last preview and its pose. Its
    /// background and view mean nothing. Throws and changes nothing when it is damaged.
    #[wasm_bindgen(js_name = setPreview)]
    pub fn set_preview(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Uint8Array")] bytes: &[u8],
    ) -> Result<(), JsError> {
        Ok(self.host.borrow_mut().viewport.set_preview(SceneUpdate::decode(bytes)?)?)
    }

    /// Takes these items out of the picture and shows them as the preview instead, so that they can be moved. They stay
    /// lifted when an update changes them. Items that are not in the scene are left out, until an update brings them.
    pub fn lift(&self, items: Vec<String>) {
        self.host.borrow_mut().viewport.lift(items);
    }

    /// Shows items of the picture a second time, as the preview, so that copies can be placed. Updates change both.
    /// Items that are not in the scene are left out, until an update brings them.
    pub fn copy(&self, items: Vec<String>) {
        self.host.borrow_mut().viewport.copy(items);
    }

    /// Where the preview lies, always counted from where it lay at first: mirrored left to right at the vertical line
    /// through (x, y), then turned counterclockwise around (x, y), then moved by (dx, dy).
    #[wasm_bindgen(js_name = placePreview)]
    pub fn place_preview(
        &self,
        dx: f64,
        dy: f64,
        degrees: f64,
        #[wasm_bindgen(js_name = mirrored)] is_mirrored: bool,
        x: f64,
        y: f64,
    ) {
        let pose = Pose { shift: [dx, dy], degrees, is_mirrored, about: [x, y] };
        self.host.borrow_mut().viewport.place_preview(pose);
    }

    /// Takes the preview away. Lifted items are back in the picture in the same frame.
    #[wasm_bindgen(js_name = clearPreview)]
    pub fn clear_preview(&self) {
        self.host.borrow_mut().viewport.clear_preview();
    }

    /// Strokes above everything else, in places of the scene: x and y of both ends and the width, as in a piece.
    /// `counts` says how many of them have each of the colours, which are four bytes each. Empty arrays take them
    /// away. Throws and changes nothing when the numbers do not fit together or are not finite.
    #[wasm_bindgen(js_name = setGuides)]
    pub fn set_guides(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Uint8Array")] colors: &[u8],
        #[wasm_bindgen(unchecked_param_type = "Uint32Array")] counts: &[u32],
        #[wasm_bindgen(unchecked_param_type = "Float32Array")] strokes: &[f32],
    ) -> Result<(), JsError> {
        Ok(self.host.borrow_mut().viewport.set_guides(guides(colors, counts, strokes)?)?)
    }

    /// Points of a grid with this distance in millimetres, starting at (0, 0). Nothing for `undefined`. Where they
    /// would lie closer together than 8 pixels, only every 2nd, 5th, 10th, 20th and so on is drawn.
    #[wasm_bindgen(js_name = setGrid)]
    pub fn set_grid(&self, #[wasm_bindgen(unchecked_param_type = "number | undefined")] step: Option<f64>) {
        self.host.borrow_mut().viewport.set_grid(step);
    }

    /// Draws one frame. Does nothing while a lost graphics device is being replaced. Once drawing has failed,
    /// this and every later call throws, and only a new viewport helps.
    pub fn render(&self) -> Result<(), JsError> {
        Ok(self.host.borrow_mut().draw()?)
    }
}
