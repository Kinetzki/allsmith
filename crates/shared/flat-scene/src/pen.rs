use std::{collections::HashMap, sync::Arc};

use crate::{Color, Mark, Piece};

/// Draws one piece of a scene.
#[derive(Debug, Clone)]
pub struct Pen {
    piece: Piece,
    known: HashMap<String, u32>,
    item: u32,
}

impl Pen {
    pub fn new(name: impl Into<String>, color: Color) -> Self {
        let piece = Piece {
            name: name.into(),
            mark: Mark::NONE,
            color,
            items: Vec::new(),
            strokes: Vec::new(),
            stroke_items: Vec::new(),
            corners: Vec::new(),
            triangles: Vec::new(),
            triangle_items: Vec::new(),
        };
        Self { piece, known: HashMap::new(), item: Piece::NO_ITEM }
    }

    /// What is drawn from now on belongs to this item.
    pub fn item(&mut self, name: impl ToString) -> &mut Self {
        let name = name.to_string();
        let next = self.piece.items.len() as u32;
        self.item = *self.known.entry(name.clone()).or_insert(next);
        if self.item == next {
            self.piece.items.push(name);
        }
        self
    }

    /// What is drawn from now on cannot be pointed at.
    pub fn no_item(&mut self) -> &mut Self {
        self.item = Piece::NO_ITEM;
        self
    }

    pub fn stroke(&mut self, from: [f64; 2], to: [f64; 2], width: f64) -> &mut Self {
        self.piece.strokes.push([from[0], from[1], to[0], to[1], width].map(|value| value as f32));
        self.piece.stroke_items.push([self.item]);
        self
    }

    /// `triangles` are indices into `corners`.
    pub fn surface(&mut self, corners: &[[f64; 2]], triangles: impl IntoIterator<Item = [u32; 3]>) -> &mut Self {
        let first = self.piece.corners.len() as u32;
        self.piece.corners.extend(corners.iter().map(|corner| corner.map(|value| value as f32)));
        for triangle in triangles {
            self.piece.triangles.push(triangle.map(|index| first + index));
            self.piece.triangle_items.push([self.item]);
        }
        self
    }

    /// Nothing when nothing was drawn.
    pub fn finish(self) -> Option<Arc<Piece>> {
        let mut piece = self.piece;
        if piece.strokes.is_empty() && piece.triangles.is_empty() {
            return None;
        }
        piece.mark = Mark::of(&piece);
        Some(Arc::new(piece))
    }
}
