use std::collections::HashSet;

use allsmith_flat_scene::Piece;

/// So many names are compared one after the other, which is faster than hashing every item of a scene.
const FEW: usize = 4;

/// Items by name. The scene need not have them, because an update may bring them.
#[derive(Default, PartialEq)]
pub(crate) struct Names(HashSet<String>);

impl Names {
    pub fn contains(&self, name: &str) -> bool {
        if self.0.len() > FEW { self.0.contains(name) } else { self.0.iter().any(|known| known == name) }
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn without(&self, others: &Self) -> Self {
        Self(self.0.difference(&others.0).cloned().collect())
    }

    /// Tells for every item of a piece whether it is meant. Nothing when none of them is.
    pub fn find_in(&self, piece: &Piece) -> Option<Vec<bool>> {
        if self.is_empty() {
            return None;
        }
        let is_meant: Vec<bool> = piece.items.iter().map(|item| self.contains(item)).collect();
        is_meant.contains(&true).then_some(is_meant)
    }
}

impl FromIterator<String> for Names {
    fn from_iter<I: IntoIterator<Item = String>>(names: I) -> Self {
        Self(names.into_iter().collect())
    }
}
