use std::fmt::{Display, Write};

/// Nested lists in round brackets, each on a line of its own.
#[derive(Debug, Default)]
pub struct Lists {
    text: String,
}

impl Lists {
    pub fn add(&mut self, words: impl Display) {
        let _ = writeln!(self.text, "({words})");
    }

    /// A list that has others in it.
    pub fn around(&mut self, words: impl Display, inside: impl FnOnce(&mut Self)) {
        let _ = writeln!(self.text, "({words}");
        inside(self);
        self.text.push_str(")\n");
    }

    /// Lists that were written apart.
    pub fn append(&mut self, lists: &str) {
        self.text.push_str(lists);
    }

    pub fn into_text(self) -> String {
        self.text
    }
}
