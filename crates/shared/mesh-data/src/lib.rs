//! Triangle meshes and the binary scene format shared by the kernel, the app and the renderer.

mod codec;
mod mesh;
mod shape;

pub use codec::{DecodeError, decode_scene, encode_scene};
pub use mesh::{IndexRange, Mesh, SceneBody};
pub use shape::{ColorRun, SceneShape, ShapeKey};
