use wgpu::{CommandEncoderDescriptor, RenderPass, TextureFormat, TextureView};

use super::{
    FlatPicture,
    guides::UploadedGuides,
    highlight::UploadedHighlight,
    pieces::UploadedPieces,
    pipelines::Pipelines,
    uniforms::{FrameUniform, GridUniform, Rewritten, StyleUniform},
};
use crate::{
    flat::Pose,
    gpu::{Gpu, targets::Targets},
    theme::{HOVER_ITEM, SELECTED_ITEM},
};

/// Draws flat scenes into a texture view.
pub struct FlatPainter {
    pipelines: Pipelines,
    /// How the camera sees the scene, and how it sees a preview in its pose.
    frame: Rewritten,
    preview_frame: Rewritten,
    veil: Rewritten,
    grid: Rewritten,
    scene: UploadedPieces,
    lit: UploadedPieces,
    selected: UploadedHighlight,
    hover: UploadedHighlight,
    preview: UploadedPieces,
    guides: UploadedGuides,
    targets: Targets,
}

impl FlatPainter {
    pub fn new(gpu: &Gpu, format: TextureFormat) -> Self {
        let pipelines = Pipelines::new(&gpu.device, format);
        Self {
            frame: Rewritten::new::<FrameUniform>(gpu, &pipelines.uniforms, "frame"),
            preview_frame: Rewritten::new::<FrameUniform>(gpu, &pipelines.uniforms, "preview frame"),
            veil: Rewritten::new::<StyleUniform>(gpu, &pipelines.uniforms, "veil"),
            grid: Rewritten::new::<GridUniform>(gpu, &pipelines.uniforms, "grid"),
            scene: UploadedPieces::default(),
            lit: UploadedPieces::default(),
            selected: UploadedHighlight::new(gpu, &pipelines, SELECTED_ITEM),
            hover: UploadedHighlight::new(gpu, &pipelines, HOVER_ITEM),
            preview: UploadedPieces::default(),
            guides: UploadedGuides::default(),
            targets: Targets::new(format, false),
            pipelines,
        }
    }

    /// Uploads what changed and submits one frame.
    pub(crate) fn paint(&mut self, gpu: &Gpu, picture: &FlatPicture, into: &TextureView) {
        self.scene.upload_changes(gpu, &self.pipelines, &picture.scene);
        self.lit.upload_changes(gpu, &self.pipelines, picture.lit.as_deref().unwrap_or_default());
        self.selected.upload_changes(gpu, &picture.highlight.selected.shapes);
        self.hover.upload_changes(gpu, &picture.highlight.hover.shapes);
        self.preview.upload_changes(gpu, &self.pipelines, &picture.preview);
        self.guides.upload_changes(gpu, picture.guides);
        self.frame.write(gpu, &FrameUniform::new(picture, &Pose::default()));
        self.preview_frame.write(gpu, &FrameUniform::new(picture, &picture.pose));
        self.veil.write(gpu, &StyleUniform::new(picture.veil(), 0.0));
        if let Some(grid) = picture.grid {
            self.grid.write(gpu, &GridUniform::new(picture, grid));
        }

        // Nothing lies behind the background, and the highlight needs a picture that is opaque everywhere.
        let [r, g, b, _] = picture.background.map(|channel| f64::from(channel) / 255.0);
        let background = wgpu::Color { r, g, b, a: 1.0 };
        let mut encoder = gpu.device.create_command_encoder(&CommandEncoderDescriptor { label: Some("frame") });
        let size = (picture.width, picture.height);
        let mut pass = self.targets.begin(&gpu.device, &mut encoder, size, background, into);
        self.draw(&mut pass, picture);
        drop(pass);
        gpu.queue.submit([encoder.finish()]);
    }

    fn draw(&self, pass: &mut RenderPass, picture: &FlatPicture) {
        pass.set_bind_group(0, &self.frame.group, &[]);
        self.scene.draw(pass, &self.pipelines.shapes);
        if picture.lit.is_some() {
            pass.set_bind_group(1, &self.veil.group, &[]);
            pass.set_pipeline(&self.pipelines.veil);
            pass.draw(0..3, 0..1);
            self.lit.draw(pass, &self.pipelines.shapes);
        }
        if picture.grid.is_some() {
            pass.set_bind_group(1, &self.grid.group, &[]);
            pass.set_pipeline(&self.pipelines.grid);
            pass.draw(0..3, 0..1);
        }
        // Hover comes last so it shows on a selected item too.
        self.selected.draw(pass, &self.pipelines);
        self.hover.draw(pass, &self.pipelines);
        pass.set_bind_group(0, &self.preview_frame.group, &[]);
        self.preview.draw(pass, &self.pipelines.shapes);
        pass.set_bind_group(0, &self.frame.group, &[]);
        self.guides.draw(pass, &self.pipelines.guides);
    }
}
