//! Draws meshes and flat drawings and answers what is under a point.

mod camera;
mod error;
mod flat;
mod gpu;
#[cfg(not(target_arch = "wasm32"))]
mod image;
#[cfg(not(target_arch = "wasm32"))]
mod offscreen;
mod pick;
mod scene;
#[cfg(target_arch = "wasm32")]
mod screen;
mod spatial;
mod theme;
mod view;
mod viewport;

pub use error::{MAX_IMAGE_SIZE, RenderError};
pub use flat::{FlatViewport, Guide, Pose};
pub use gpu::Drawable;
#[cfg(not(target_arch = "wasm32"))]
pub use offscreen::OffscreenRenderer;
pub use pick::{Pick, PickKind};
#[cfg(target_arch = "wasm32")]
pub use screen::{Backend, Screen, Trouble};
pub use view::{Projection, Section, StandardView, ViewSpec};
pub use viewport::Viewport;
