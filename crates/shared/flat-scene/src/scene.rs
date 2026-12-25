use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::{Mark, packed};

/// sRGB with opacity.
pub type Color = [u8; 4];

/// An upright rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct View {
    pub min: [f64; 2],
    pub max: [f64; 2],
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlatScene {
    pub background: Color,
    /// What is shown when nobody has chosen a part of it.
    pub view: View,
    /// In the order they are drawn. Their names are unique.
    pub pieces: Vec<Arc<Piece>>,
}

/// Everything of one kind, in one colour. `Pen` makes them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Piece {
    pub name: String,
    /// Two pieces with the same mark are drawn alike.
    pub mark: Mark,
    pub color: Color,
    /// What can be pointed at. The arrays below refer to it.
    pub items: Vec<String>,
    /// Straight strokes with round ends: x and y of both ends, then the width. At width 0 they are as thin as the
    /// screen allows, at any scale. A stroke with equal ends is a dot.
    #[serde(with = "packed")]
    pub strokes: Vec<[f32; 5]>,
    /// The item of each stroke, or `NO_ITEM`.
    #[serde(with = "packed")]
    pub stroke_items: Vec<[u32; 1]>,
    #[serde(with = "packed")]
    pub corners: Vec<[f32; 2]>,
    /// Indices into `corners`.
    #[serde(with = "packed")]
    pub triangles: Vec<[u32; 3]>,
    /// The item of each triangle, or `NO_ITEM`.
    #[serde(with = "packed")]
    pub triangle_items: Vec<[u32; 1]>,
}

impl Piece {
    /// Stands for something that cannot be pointed at.
    pub const NO_ITEM: u32 = u32::MAX;

    pub fn item(&self, index: u32) -> Option<&str> {
        self.items.get(index as usize).map(String::as_str)
    }
}
