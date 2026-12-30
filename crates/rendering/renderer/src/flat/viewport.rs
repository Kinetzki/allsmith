use std::{collections::BTreeMap, sync::Arc};

use allsmith_flat_scene::{Mark, SceneUpdate};
use glam::DVec2;
use wgpu::{TextureFormat, TextureView};

use super::{
    FlatCamera, Grid, Guide, GuideStroke, Highlight, Pose,
    camera::Spot,
    drawing::{Drawing, pieces_after},
    guides,
    lit::Lit,
    pick::{PixelSize, pick},
    preview::Preview,
};
use crate::{
    RenderError,
    camera::Size,
    gpu::{Drawable, FlatPainter, FlatPicture, Gpu},
};

/// An interactive view of a flat scene, without the drawing. Points of the picture are in CSS pixels from the top left
/// corner, places in the scene in millimetres with y pointing up.
///
/// From the bottom to the top it shows the scene, what is lit in it, a grid, the highlight, a preview and guides. The
/// last two are only looked at: nothing else here takes notice of them.
pub struct FlatViewport {
    drawing: Drawing,
    lit: Lit,
    highlight: Highlight,
    preview: Preview,
    /// Others after every change, so that the painter can tell when it has to upload them again.
    guides: Arc<[GuideStroke]>,
    grid: Option<Grid>,
    camera: FlatCamera,
    /// Absent while the view is hidden or not laid out yet.
    size: Option<Size>,
    pixel_ratio: f64,
    goal: Goal,
}

/// What to show as soon as there are a scene and a size.
#[derive(Default)]
struct Goal {
    is_fit: bool,
    spot: Option<Spot>,
}

impl Goal {
    const FIT: Self = Self { is_fit: true, spot: None };
}

impl Default for FlatViewport {
    fn default() -> Self {
        Self {
            drawing: Drawing::default(),
            lit: Lit::default(),
            highlight: Highlight::default(),
            preview: Preview::default(),
            guides: Arc::default(),
            grid: None,
            camera: FlatCamera::default(),
            size: None,
            pixel_ratio: 1.0,
            goal: Goal::FIT,
        }
    }
}

impl FlatViewport {
    /// Takes over the pieces of the new scene and keeps everything else. Only the first scene, and the first after
    /// `clear`, is fitted. An update that is damaged or does not follow on `marks` changes nothing.
    pub fn update(&mut self, update: SceneUpdate) -> Result<(), RenderError> {
        self.drawing.update(&update)?;
        self.preview.update(&self.drawing.pieces);
        self.follow_items();
        self.pursue_goal();
        Ok(())
    }

    /// The pieces that are here, for `FlatScene::update_for`.
    pub fn marks(&self) -> BTreeMap<String, Mark> {
        self.drawing.pieces.iter().map(|shown| (shown.piece.name.clone(), shown.piece.mark)).collect()
    }

    /// Forgets everything but the grid.
    pub fn clear(&mut self) {
        self.drawing.clear();
        self.lit = Lit::default();
        self.highlight = Highlight::default();
        self.preview = Preview::default();
        self.guides = Arc::default();
        self.goal = Goal::FIT;
    }

    /// Keeps the middle and the scale. A view that is less than one pixel wide or high shows nothing. `fit` and `show`
    /// then wait for the next size.
    pub fn resize(&mut self, css_width: f64, css_height: f64, pixel_ratio: f64) {
        let is_visible = |length: f64| length.is_finite() && length >= 1.0;
        self.size =
            (is_visible(css_width) && is_visible(css_height)).then_some(Size { width: css_width, height: css_height });
        self.pixel_ratio = if pixel_ratio.is_finite() && pixel_ratio > 0.0 { pixel_ratio } else { 1.0 };
        self.pursue_goal();
    }

    /// Moves the scene along with the pointer.
    pub fn pan(&mut self, dx: f64, dy: f64) {
        if dx.is_finite() && dy.is_finite() {
            self.camera.pan(dx, dy);
        }
    }

    /// Enlarges the picture `factor` times, keeping the place under the pointer. Stops at one micrometre per pixel,
    /// and when the scene has become twenty times smaller than fitted.
    pub fn zoom(&mut self, factor: f64, x: f64, y: f64) {
        let at = DVec2::new(x, y);
        if let (Some(view), Some(size)) = (&self.drawing.view, self.size)
            && factor.is_finite()
            && factor > 0.0
            && at.is_finite()
        {
            self.camera.zoom(factor, at, view, size);
        }
    }

    /// Shows the whole view of the scene with a small margin.
    pub fn fit(&mut self) {
        self.goal = Goal::FIT;
        self.pursue_goal();
    }

    /// Brings a place of the scene into the middle. The scale stays, unless less than `radius` millimetres around the
    /// place would be visible. With `is_close` it also comes nearer, until not much more than that is visible.
    pub fn show(&mut self, x: f64, y: f64, radius: f64, is_close: bool) {
        let place = DVec2::new(x, y);
        // Like a place, a radius has to be a number that the graphics device can express.
        if place.is_finite() && (radius as f32).is_finite() {
            self.goal.spot = Some(Spot { place, radius, is_close });
            self.pursue_goal();
        }
    }

    fn pursue_goal(&mut self) {
        let (Some(view), Some(size)) = (&self.drawing.view, self.size) else { return };
        let goal = std::mem::take(&mut self.goal);
        if goal.is_fit {
            self.camera = FlatCamera::fitted(view, size);
        }
        if let Some(spot) = goal.spot {
            self.camera.show(spot, size);
        }
    }

    /// The names of the items at a point, the one that is most likely meant first: the uppermost, but a thin line
    /// close to the pointer goes before a wide area. Items that are lifted are not there.
    pub fn pick(&self, x: f64, y: f64) -> Vec<String> {
        let at = DVec2::new(x, y);
        let Some(size) = self.size.filter(|_| at.is_finite()) else { return Vec::new() };
        let pixel = PixelSize { css: self.camera.pixel, device: self.camera.pixel / self.pixel_ratio };
        pick(&self.drawing.pieces, &self.preview.lifted, self.camera.place(at, size), pixel)
    }

    /// The place in the scene at a point of the picture.
    pub fn position(&self, x: f64, y: f64) -> [f64; 2] {
        self.camera.place(DVec2::new(x, y), self.visible_size()).to_array()
    }

    /// Replaces the highlight. Items that are not in the scene are not drawn, until an update brings them.
    pub fn set_highlight(&mut self, hover: Option<String>, selected: Vec<String>) {
        self.highlight.set(hover, selected, &self.drawing.pieces, &self.preview.lifted);
    }

    /// Dims everything but these items, until there are none. Items that are not in the scene are left out, until an
    /// update brings them.
    pub fn set_lit(&mut self, items: Vec<String>) {
        self.lit.set(items.into_iter().collect(), &self.drawing.pieces, &self.preview.lifted);
    }

    /// Shows a scene of its own as the preview, until `clear_preview`. Replaces the last preview and its pose. The
    /// background and the view of the scene mean nothing. A damaged one changes nothing.
    pub fn set_preview(&mut self, scene: SceneUpdate) -> Result<(), RenderError> {
        let pieces = pieces_after(&[], &scene).map_err(RenderError::BadScene)?;
        self.replace_preview(Preview::of_pieces(pieces));
        Ok(())
    }

    /// Takes items out of the scene and shows them as the preview instead of the last one. They stay lifted when an
    /// update changes them. Items that are not in the scene are left out, until an update brings them.
    pub fn lift(&mut self, items: Vec<String>) {
        self.replace_preview(Preview::lifting(items.into_iter().collect(), &self.drawing.pieces));
    }

    /// Shows items of the scene a second time, as the preview instead of the last one. Updates change both. Items that
    /// are not in the scene are left out, until an update brings them.
    pub fn copy(&mut self, items: Vec<String>) {
        self.replace_preview(Preview::copying(items.into_iter().collect(), &self.drawing.pieces));
    }

    /// Replaces the pose of the preview. One with numbers that make no sense is ignored.
    pub fn place_preview(&mut self, pose: Pose) {
        if pose.is_sound() {
            self.preview.pose = pose;
        }
    }

    /// Takes the preview away. Lifted items are back in the scene.
    pub fn clear_preview(&mut self) {
        self.replace_preview(Preview::default());
    }

    fn replace_preview(&mut self, preview: Preview) {
        self.preview = preview;
        self.follow_items();
    }

    /// Finds what is lit or marked in another scene, or after something was lifted or put back.
    fn follow_items(&mut self) {
        self.lit.update(&self.drawing.pieces, &self.preview.lifted);
        self.highlight.update(&self.drawing.pieces, &self.preview.lifted);
    }

    /// Replaces the strokes above everything else. Damaged ones change nothing.
    pub fn set_guides(&mut self, guides: Vec<Guide>) -> Result<(), RenderError> {
        self.guides = guides::checked(&guides)?;
        Ok(())
    }

    /// Shows points this many millimetres apart, starting at the origin. Where they would lie closer together than 8
    /// CSS pixels, only every 2nd, 5th, 10th, 20th and so on is drawn. Nothing without a step or with one that makes no
    /// sense.
    pub fn set_grid(&mut self, step: Option<f64>) {
        self.grid = step.and_then(Grid::new);
    }

    fn visible_size(&self) -> Size {
        self.size.unwrap_or(Size { width: 1.0, height: 1.0 })
    }
}

impl Drawable for FlatViewport {
    type Painter = FlatPainter;

    fn new_painter(gpu: &Gpu, format: TextureFormat) -> FlatPainter {
        FlatPainter::new(gpu, format)
    }

    fn pixel_size(&self) -> (u32, u32) {
        self.visible_size().in_pixels(self.pixel_ratio)
    }

    fn paint(&self, painter: &mut FlatPainter, gpu: &Gpu, (width, height): (u32, u32), into: &TextureView) {
        let picture = FlatPicture {
            background: self.drawing.background,
            scene: self.preview.rest_of(&self.drawing.pieces).collect(),
            lit: self.lit.pieces(),
            grid: self.grid,
            highlight: &self.highlight,
            preview: self.preview.pieces().collect(),
            pose: self.preview.pose,
            guides: &self.guides,
            camera: self.camera,
            size: self.visible_size(),
            width,
            height,
        };
        painter.paint(gpu, &picture, into);
    }
}
