use thiserror::Error;

pub const MAX_IMAGE_SIZE: u32 = 4096;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum RenderError {
    #[error("no graphics adapter is available: {0}")]
    Unavailable(String),
    #[error("image size {width}x{height} must be between 1 and {MAX_IMAGE_SIZE}")]
    BadSize { width: u32, height: u32 },
    #[error("mesh {body} is damaged: {reason}")]
    BadMesh { body: String, reason: String },
    #[error("the drawing cannot be shown: {0}")]
    BadScene(String),
    #[error("rendering failed: {0}")]
    Failed(String),
}
