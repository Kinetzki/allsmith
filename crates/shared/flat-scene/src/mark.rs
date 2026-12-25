use std::{
    fmt,
    hash::{DefaultHasher, Hash, Hasher},
    str::FromStr,
};

use serde::{Deserialize, Serialize};

use crate::{Piece, UnreadableScene};

/// Tells pieces with different content apart. It is written as text, because a number of this size loses its last
/// digits in JavaScript.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Mark(u64);

impl Mark {
    /// Of a piece that is still being drawn.
    pub(crate) const NONE: Self = Self(0);

    pub(crate) fn of(piece: &Piece) -> Self {
        let mut hasher = DefaultHasher::new();
        (&piece.name, piece.color, &piece.items).hash(&mut hasher);
        numbers(&mut hasher, &piece.strokes, f32::to_bits);
        numbers(&mut hasher, &piece.stroke_items, |item| item);
        numbers(&mut hasher, &piece.corners, f32::to_bits);
        numbers(&mut hasher, &piece.triangles, |index| index);
        numbers(&mut hasher, &piece.triangle_items, |item| item);
        Self(hasher.finish())
    }
}

fn numbers<T: Copy, const N: usize>(hasher: &mut DefaultHasher, rows: &[[T; N]], bits: impl Fn(T) -> u32) {
    rows.len().hash(hasher);
    rows.iter().flatten().for_each(|number| bits(*number).hash(hasher));
}

impl fmt::Display for Mark {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:016x}", self.0)
    }
}

impl fmt::Debug for Mark {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl From<Mark> for String {
    fn from(mark: Mark) -> Self {
        mark.to_string()
    }
}

impl FromStr for Mark {
    type Err = UnreadableScene;
    fn from_str(text: &str) -> Result<Self, UnreadableScene> {
        let number = u64::from_str_radix(text, 16);
        number.map(Self).map_err(|_| UnreadableScene(format!("{text:?} does not mark a piece")))
    }
}

impl TryFrom<String> for Mark {
    type Error = UnreadableScene;
    fn try_from(text: String) -> Result<Self, UnreadableScene> {
        text.parse()
    }
}
