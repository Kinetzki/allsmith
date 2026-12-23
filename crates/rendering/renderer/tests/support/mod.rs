#![allow(dead_code, unused_imports, reason = "every test file uses a part of this")]

mod picture;
mod shapes;

pub use picture::Picture;
pub use shapes::{body, cuboid, cuboid_with_hole, enclosure, large_assembly, moved, ribs};
