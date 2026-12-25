use std::sync::Arc;

use allsmith_flat_scene::{Color, Piece};
use glam::DVec2;

use crate::{
    camera::Size,
    flat::{FlatCamera, Grid, GuideStroke, Highlight, Pose},
};

/// Everything that decides how a frame looks, from the bottom to the top.
pub(crate) struct FlatPicture<'a> {
    pub background: Color,
    pub scene: Vec<&'a Arc<Piece>>,
    pub grid: Option<Grid>,
    pub highlight: &'a Highlight,
    pub preview: Vec<&'a Arc<Piece>>,
    pub pose: Pose,
    pub guides: &'a Arc<[GuideStroke]>,
    pub camera: FlatCamera,
    pub size: Size,
    /// Device pixels.
    pub width: u32,
    pub height: u32,
}

impl FlatPicture<'_> {
    /// Pages have a light background, boards a dark one.
    pub fn is_on_paper(&self) -> bool {
        let [red, green, blue, _] = self.background.map(u32::from);
        red + green + blue > 3 * 128
    }

    /// Width and height in device pixels.
    pub fn viewport(&self) -> DVec2 {
        DVec2::new(self.width.into(), self.height.into())
    }

    /// Device pixels per CSS pixel.
    pub fn pixel_ratio(&self) -> DVec2 {
        self.viewport() / DVec2::new(self.size.width, self.size.height)
    }

    /// Device pixels per millimetre.
    pub fn scale(&self) -> DVec2 {
        self.pixel_ratio() / self.camera.pixel
    }
}
