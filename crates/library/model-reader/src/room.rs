//! How much is written for one file.

use std::cell::Cell;

/// Each model has everything that it needs, so the same can be in many of them.
const MAX_BYTES: usize = 32 * 1024 * 1024;

/// What a name or the look at one counts.
pub const NAME_BYTES: usize = 64;

/// What is left of it. Everything is taken before it is written, because a small file could become a huge one.
pub struct Room(Cell<usize>);

impl Default for Room {
    fn default() -> Self {
        Self(Cell::new(MAX_BYTES))
    }
}

impl Room {
    /// Once it does not suffice nothing is left, so that the rest of the file takes no time either.
    pub fn take(&self, bytes: usize) -> Result<(), String> {
        let left = self.0.get().checked_sub(bytes);
        self.0.set(left.unwrap_or_default());
        left.map(drop).ok_or_else(|| "all models of the file together are larger than 32 MB".to_owned())
    }
}
