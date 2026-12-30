use std::{collections::BTreeMap, sync::Arc};

use allsmith_mesh_data::{SceneBody, SceneShape, ShapeKey};
use glam::{DVec2, DVec3};
use wgpu::{TextureFormat, TextureView};

use crate::{
    Pick, Projection, RenderError, Section, StandardView, ViewSpec,
    camera::{Camera, Lens, Size},
    gpu::{Drawable, Gpu, Painter, Picture},
    pick::{pick, surface_at},
    scene::Scene,
    spatial::{Bounds, Plane},
};

/// An interactive view of a scene, without the drawing. Positions and sizes are in CSS pixels
/// from the top left corner.
pub struct Viewport {
    scene: Scene,
    camera: Camera,
    highlight: Highlight,
    section: Option<Plane>,
    size: Size,
    pixel_ratio: f64,
}

#[derive(Default)]
pub(crate) struct Highlight {
    pub hover: Option<Pick>,
    pub selected: Vec<Pick>,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            scene: Scene::default(),
            camera: Camera::default(),
            highlight: Highlight::default(),
            section: None,
            size: Size { width: 1.0, height: 1.0 },
            pixel_ratio: 1.0,
        }
    }
}

impl Viewport {
    /// The shape with this key, as long as a body has it.
    pub fn shape(&self, key: ShapeKey) -> Option<Arc<SceneShape>> {
        self.scene.shape(key).map(|shape| Arc::clone(&shape.source))
    }

    /// Replaces every body and keeps the camera. A damaged body leaves the old scene in place.
    pub fn set_scene(&mut self, bodies: Vec<SceneBody>) -> Result<(), RenderError> {
        self.scene.replace(bodies)?;
        self.highlight = Highlight::default();
        Ok(())
    }

    /// Adds bodies, or replaces those with the same id. A damaged body changes nothing.
    /// Highlights on replaced bodies are dropped, because their faces may be numbered differently.
    pub fn update_bodies(&mut self, bodies: Vec<SceneBody>) -> Result<(), RenderError> {
        let ids: Vec<String> = bodies.iter().map(|body| body.id.clone()).collect();
        self.scene.update(bodies)?;
        ids.iter().for_each(|id| self.forget_highlight(id));
        Ok(())
    }

    pub fn remove_body(&mut self, id: &str) {
        self.scene.remove(id);
        self.forget_highlight(id);
    }

    /// Replaces where bodies go until the scene is fully exploded, in millimetres. A way holds for all bodies whose
    /// names begin like that, also for those that come later. No name in it may begin like another one. A damaged way
    /// leaves the old ones in place.
    pub fn set_ways(&mut self, ways: BTreeMap<String, [f32; 3]>) -> Result<(), RenderError> {
        self.scene.set_ways(ways)
    }

    /// Shows how much of their ways the bodies have gone: 0 is put together, 1 is fully apart.
    pub fn explode(&mut self, share: f64) {
        if !share.is_nan() {
            self.scene.explode(share.clamp(0.0, 1.0));
        }
    }

    /// Hides all bodies whose names begin like one of these, also those that come later, and shows all others. A
    /// hidden body is neither drawn nor picked, and does not count for `fit`.
    pub fn set_hidden(&mut self, beginnings: Vec<String>) {
        self.scene.hide(beginnings);
    }

    /// Cuts the view open until the next call. What lies in front of the section is neither drawn nor picked, and the
    /// bodies behind it are filled where it goes through them. One without a direction or a place changes nothing.
    pub fn set_section(&mut self, section: Option<Section>) -> Result<(), RenderError> {
        let plane = |Section { normal, distance }: Section| {
            Plane::new(DVec3::from_array(normal.map(f64::from)), distance.into())
                .ok_or_else(|| RenderError::Failed("the section has no direction or no place".to_owned()))
        };
        self.section = section.map(plane).transpose()?;
        Ok(())
    }

    /// The smallest and the largest corner of all that is not hidden, whether it is cut away or not.
    pub fn extent(&self) -> Option<[[f64; 3]; 2]> {
        let Bounds { min, max } = Bounds::around(self.scene.corners());
        min.is_finite().then(|| [min.to_array(), max.to_array()])
    }

    fn forget_highlight(&mut self, id: &str) {
        self.highlight.hover.take_if(|pick| pick.body == id);
        self.highlight.selected.retain(|pick| pick.body != id);
    }

    /// Sizes that are not positive numbers count as one pixel.
    pub fn resize(&mut self, width: f64, height: f64, pixel_ratio: f64) {
        let usable = |value: f64, fallback: f64| if value.is_finite() && value > 0.0 { value } else { fallback };
        self.size = Size { width: usable(width, 1.0).max(1.0), height: usable(height, 1.0).max(1.0) };
        self.pixel_ratio = usable(pixel_ratio, 1.0);
    }

    /// Turns the camera around the middle of the view.
    pub fn orbit(&mut self, dx: f64, dy: f64) {
        if dx.is_finite() && dy.is_finite() {
            self.camera.orbit(dx, dy);
        }
    }

    /// Moves the model along with the cursor.
    pub fn pan(&mut self, dx: f64, dy: f64) {
        if dx.is_finite() && dy.is_finite() {
            self.camera.pan(dx, dy, self.size);
        }
    }

    /// Enlarges the picture `factor` times, keeping the point under the cursor in place.
    pub fn zoom(&mut self, factor: f64, x: f64, y: f64) {
        if !(factor.is_finite() && factor > 0.0 && x.is_finite() && y.is_finite()) {
            return;
        }
        let surface = surface_at(&self.scene, &self.lens(), DVec2::new(x, y));
        let depth = surface.map_or(0.0, |(_, hit)| self.camera.depth_behind_target(hit.depth));
        self.camera.zoom(factor, x, y, depth, self.size);
    }

    /// Looks from a named direction at the whole scene.
    pub fn set_standard_view(&mut self, view: StandardView) {
        self.camera.look_from(view);
        self.fit();
    }

    pub fn set_projection(&mut self, projection: Projection) {
        self.camera.set_projection(projection);
    }

    /// Shows the whole scene without turning. Does nothing when the scene is empty.
    pub fn fit(&mut self) {
        self.camera.fit(&self.scene.corners().collect::<Vec<_>>(), self.size);
    }

    pub fn set_view(&mut self, view: &ViewSpec) -> Result<(), RenderError> {
        self.camera = Camera::from_spec(view, &self.scene.corners().collect::<Vec<_>>(), self.size)?;
        Ok(())
    }

    /// Where the viewer stands. Only `set_camera` knows what the numbers mean.
    pub fn camera(&self) -> [f64; 9] {
        self.camera.to_numbers()
    }

    /// Goes back to where a view stood when it was asked for its `camera`. Any other numbers change nothing.
    pub fn set_camera(&mut self, camera: &[f64]) -> Result<(), RenderError> {
        let no_camera = || RenderError::Failed("these numbers are no camera".to_owned());
        self.camera = Camera::from_numbers(camera).ok_or_else(no_camera)?;
        Ok(())
    }

    /// Faces the front of a plane, with its origin in the middle, at the current scale.
    pub fn look_at_plane(&mut self, origin: [f32; 3], normal: [f32; 3], up: [f32; 3]) {
        let [origin, normal, up] = [origin, normal, up].map(|v| DVec3::from_array(v.map(f64::from)));
        self.camera.look_at_plane(origin, normal, up);
    }

    /// The face or edge under a point.
    pub fn pick(&self, x: f64, y: f64) -> Option<Pick> {
        let at = DVec2::new(x, y);
        if at.is_finite() { pick(&self.scene, &self.lens(), at) } else { None }
    }

    /// Picks that do not exist in the scene are not drawn.
    pub fn set_highlight(&mut self, hover: Option<Pick>, selected: Vec<Pick>) {
        self.highlight = Highlight { hover, selected };
    }

    /// Column-major matrix from model millimetres to clip space, for overlays. Depth runs from 0 at
    /// the near plane to 1 at the far one, the reverse of what the shaders use.
    pub fn view_projection(&self) -> [f32; 16] {
        let mut matrix = self.lens().view_projection();
        matrix.set_row(2, matrix.row(3) - matrix.row(2));
        matrix.as_mat4().to_cols_array()
    }

    fn lens(&self) -> Lens {
        let mut lens = self.camera.lens(self.scene.corners(), self.size);
        lens.section = self.section;
        lens
    }
}

impl Drawable for Viewport {
    type Painter = Painter;

    fn new_painter(gpu: &Gpu, format: TextureFormat) -> Painter {
        Painter::new(gpu, format)
    }

    fn pixel_size(&self) -> (u32, u32) {
        self.size.in_pixels(self.pixel_ratio)
    }

    fn paint(&self, painter: &mut Painter, gpu: &Gpu, (width, height): (u32, u32), into: &TextureView) {
        let picture = Picture { scene: &self.scene, lens: self.lens(), highlight: &self.highlight, width, height };
        painter.paint(gpu, &picture, into);
    }
}
