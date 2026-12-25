#![allow(dead_code, unused_imports, reason = "every test file uses a part of this")]

mod components;
mod overlays;
mod photos;
mod picture;
mod scenes;
mod shapes;
mod views;

pub use components::{board_with_components, linear, mountings, plate, taken_apart};
pub use overlays::{HOVER, SELECTED, board, guide, names, shifted, symbol};
pub use photos::{
    BACKGROUND, GREEN, RED, YELLOW, assert_color, assert_fills, over, photograph, pixel, renderer, surface,
};
pub use picture::Picture;
pub use scenes::{rectangle, scene};
pub use shapes::{Builder, body, cuboid, cuboid_with_hole, enclosure, large_assembly, moved, reshaped, ribs};
pub use views::showing;
