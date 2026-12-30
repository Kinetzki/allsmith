//! Rust twins of the structures in `shaders/frame.wgsl`.

use allsmith_mesh_data::SceneBody;
use bytemuck::{Pod, Zeroable};
use glam::DMat3;

use crate::{
    camera::Lens,
    scene::Body,
    spatial::Plane,
    theme::{BACKGROUND_BOTTOM, BACKGROUND_TOP, Color, LineStyle},
};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct FrameUniform {
    view: [f32; 16],
    projection: [f32; 16],
    background_top: Color,
    background_bottom: Color,
    viewport: [f32; 2],
    pixel_ratio: f32,
    line_lift: f32,
    near: f32,
    is_perspective: u32,
    section_margin: f32,
    padding: u32,
    section: [f32; 4],
}

/// Nothing lies in front of it.
const NO_SECTION: [f32; 4] = [0.0, 0.0, 0.0, -1.0];

impl FrameUniform {
    /// `width` and `height` are in device pixels.
    pub fn new(lens: &Lens, width: u32, height: u32) -> Self {
        Self {
            view: lens.view.as_mat4().to_cols_array(),
            projection: lens.projection.as_mat4().to_cols_array(),
            background_top: BACKGROUND_TOP,
            background_bottom: BACKGROUND_BOTTOM,
            viewport: [width as f32, height as f32],
            pixel_ratio: (f64::from(height) / lens.size.height) as f32,
            line_lift: lens.line_lift() as f32,
            near: lens.near as f32,
            is_perspective: lens.is_perspective.into(),
            section_margin: Plane::MARGIN as f32,
            padding: 0,
            section: lens.section.map_or(NO_SECTION, |section| section.factors()),
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct BodyUniform {
    transform: [f32; 16],
    normal: [[f32; 4]; 3],
    color: Color,
    is_mirrored: u32,
    padding: [u32; 3],
}

impl BodyUniform {
    /// Of something that is given in the coordinates of the world.
    pub const WORLD: Self = Self {
        transform: SceneBody::IDENTITY,
        normal: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]],
        color: [0.0; 4],
        is_mirrored: 0,
        padding: [0; 3],
    };

    pub fn new(body: &Body) -> Self {
        let normal = DMat3::from_mat4(body.to_local).transpose();
        Self {
            transform: body.to_world.as_mat4().to_cols_array(),
            normal: [normal.x_axis, normal.y_axis, normal.z_axis].map(|axis| axis.as_vec3().extend(0.0).to_array()),
            color: body.color,
            is_mirrored: body.is_mirrored().into(),
            padding: [0; 3],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct StyleUniform {
    color: Color,
    line_width: f32,
    lift: f32,
    padding: [u32; 2],
}

impl From<&LineStyle> for StyleUniform {
    fn from(style: &LineStyle) -> Self {
        Self { color: style.color, line_width: style.width, lift: style.lift, padding: [0; 2] }
    }
}

impl From<Color> for StyleUniform {
    fn from(color: Color) -> Self {
        Self { color, line_width: 0.0, lift: 0.0, padding: [0; 2] }
    }
}
