//! Rust twins of the structures in `shaders/flat.wgsl`.

use bytemuck::{Pod, Zeroable, bytes_of};
use glam::DVec2;
use wgpu::{BindGroup, Buffer};

use super::FlatPicture;
use crate::{
    flat::{Grid, Pose},
    gpu::{Gpu, recipe::UniformLayout},
    theme::{Color, GRID_POINT, HIGHLIGHT_ON_PAPER},
};

/// A uniform that is written again for every frame.
pub(super) struct Rewritten {
    buffer: Buffer,
    pub group: BindGroup,
}

impl Rewritten {
    pub fn new<T: Pod>(gpu: &Gpu, layout: &UniformLayout, label: &str) -> Self {
        let (buffer, group) = layout.uniform_buffer(gpu, label, &T::zeroed());
        Self { buffer, group }
    }

    pub fn write(&self, gpu: &Gpu, value: &impl Pod) {
        gpu.queue.write_buffer(&self.buffer, 0, bytes_of(value));
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct FrameUniform {
    center: [f32; 2],
    shift: [f32; 2],
    right: [f32; 2],
    up: [f32; 2],
    scale: [f32; 2],
    viewport: [f32; 2],
    pixel_ratio: f32,
    surface_highlight: f32,
    padding: [u32; 2],
}

impl FrameUniform {
    /// For what lies in the scene with this pose.
    pub fn new(picture: &FlatPicture, pose: &Pose) -> Self {
        let exact_center = pose.before(picture.camera.center);
        let center = exact_center.as_vec2();
        let turn = pose.turn();
        let shift = turn * (center.as_dvec2() - exact_center) * picture.scale();
        Self {
            center: center.to_array(),
            shift: shift.as_vec2().to_array(),
            right: turn.x_axis.as_vec2().to_array(),
            up: turn.y_axis.as_vec2().to_array(),
            scale: picture.scale().as_vec2().to_array(),
            viewport: picture.viewport().as_vec2().to_array(),
            pixel_ratio: picture.pixel_ratio().y as f32,
            surface_highlight: if picture.is_on_paper() { HIGHLIGHT_ON_PAPER } else { 1.0 },
            padding: [0; 2],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct StyleUniform {
    color: Color,
    growth: f32,
    padding: [u32; 3],
}

impl StyleUniform {
    pub fn new(color: Color, growth: f32) -> Self {
        Self { color, growth, padding: [0; 3] }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct GridUniform {
    color: Color,
    origin: [f32; 2],
    distance: [f32; 2],
    size: f32,
    padding: [u32; 3],
}

impl GridUniform {
    pub fn new(picture: &FlatPicture, grid: Grid) -> Self {
        let step = grid.visible_step(picture.camera.pixel);
        let center = picture.camera.center;
        // Counted from the point next to the middle, the numbers stay small wherever in the scene that is.
        let from_center = (center / step).round() * step - center;
        let origin = picture.viewport() / 2.0 + from_center * picture.scale() * DVec2::new(1.0, -1.0);
        // One CSS pixel, but never a part of a device pixel. A tenth more is no reason for another one.
        let size = (picture.pixel_ratio().y - 0.1).ceil().max(1.0);
        Self {
            color: GRID_POINT,
            origin: origin.as_vec2().to_array(),
            distance: (step * picture.scale()).as_vec2().to_array(),
            size: size as f32,
            padding: [0; 3],
        }
    }
}
