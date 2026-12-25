use std::sync::Arc;

use allsmith_flat_scene::Piece;

use super::{Names, ShownPiece};

/// Items that are drawn once more above the scene.
#[derive(Default)]
pub(crate) struct Highlight {
    pub selected: Marked,
    pub hover: Marked,
}

/// Items by name, and what they consist of in the scene on screen.
#[derive(Default)]
pub(crate) struct Marked {
    names: Names,
    /// Another one after every change, so that the painter can tell when it has to upload again.
    pub shapes: Arc<Shapes>,
}

#[derive(Default)]
pub(crate) struct Shapes {
    pub strokes: Vec<[f32; 5]>,
    pub corners: Vec<[f32; 2]>,
    pub triangles: Vec<[u32; 3]>,
}

impl Highlight {
    /// Items that are lifted out of the scene are remembered, but not marked.
    pub fn set(&mut self, hover: Option<String>, selected: Vec<String>, scene: &[Arc<ShownPiece>], lifted: &Names) {
        let (hover, selected) = (hover.into_iter().collect(), selected.into_iter().collect());
        for (marked, names) in [(&mut self.hover, hover), (&mut self.selected, selected)] {
            if marked.names != names {
                *marked = Marked { shapes: Arc::new(Shapes::of(&names, scene, lifted)), names };
            }
        }
    }

    /// Follows the items into another scene, or marks others of them after some were lifted or put back.
    pub fn update(&mut self, scene: &[Arc<ShownPiece>], lifted: &Names) {
        for marked in [&mut self.hover, &mut self.selected] {
            marked.shapes = Arc::new(Shapes::of(&marked.names, scene, lifted));
        }
    }
}

impl Shapes {
    fn of(names: &Names, scene: &[Arc<ShownPiece>], lifted: &Names) -> Self {
        let names = names.without(lifted);
        let mut shapes = Self::default();
        for shown in scene {
            if let Some(is_meant) = names.find_in(&shown.piece) {
                shapes.add(&shown.piece, &is_meant);
            }
        }
        shapes
    }

    fn add(&mut self, piece: &Piece, is_item_meant: &[bool]) {
        let is_meant = |[item]: &[u32; 1]| is_item_meant.get(*item as usize) == Some(&true);
        let strokes = piece.strokes.iter().zip(&piece.stroke_items);
        self.strokes.extend(strokes.filter(|(_, item)| is_meant(item)).map(|(stroke, _)| stroke));
        for (corners, item) in piece.triangles.iter().zip(&piece.triangle_items) {
            if is_meant(item) {
                let first = self.corners.len() as u32;
                self.corners.extend(corners.map(|corner| piece.corners[corner as usize]));
                self.triangles.push([first, first + 1, first + 2]);
            }
        }
    }
}
