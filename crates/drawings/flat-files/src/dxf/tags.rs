use std::fmt::{Display, Write};

use super::text::escape;

/// A DXF file is a list of tags: a group code on one line and its value on the next.
#[derive(Default)]
pub struct Tags {
    text: String,
    handles: u32,
}

/// Identifies an object within the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Handle(u32);

impl Handle {
    /// The owner of objects that belong to the file itself.
    pub(super) const NONE: Self = Self(0);
}

impl Display for Handle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:X}", self.0)
    }
}

impl Tags {
    /// Writes a value that this program chose itself. Text from outside goes through `user_text`.
    pub fn tag(&mut self, code: u16, value: impl Display) {
        // Writing to a string cannot fail.
        let _ = write!(self.text, "{code}\r\n{value}\r\n");
    }

    pub fn number(&mut self, code: u16, value: f64) {
        self.rounded(code, value, 6);
    }

    /// For numbers that are no lengths, such as the share of a circle that an arc has.
    pub fn exact(&mut self, code: u16, value: f64) {
        self.rounded(code, value, 15);
    }

    fn rounded(&mut self, code: u16, value: f64, places: usize) {
        let text = format!("{value:.places$}");
        let text = text.trim_end_matches('0');
        let text = if text.ends_with('.') { format!("{text}0") } else { text.to_owned() };
        self.tag(code, if text == "-0.0" { "0.0" } else { &text });
    }

    /// Writes X, Y and Z under `code`, `code + 10` and `code + 20`.
    pub fn point(&mut self, code: u16, [x, y]: [f64; 2]) {
        self.number(code, x);
        self.number(code + 10, y);
        self.number(code + 20, 0.0);
    }

    pub fn user_text(&mut self, code: u16, text: &str) {
        self.tag(code, escape(text));
    }

    /// Starts an object under a new handle and returns that handle.
    pub fn object(&mut self, kind: &str, owner: Handle, classes: &[&str]) -> Handle {
        self.tag(0, kind);
        // DIMSTYLE is the one kind whose handle has another code.
        self.identity(if kind == "DIMSTYLE" { 105 } else { 5 }, owner, classes)
    }

    /// Continues a table after its name.
    pub(super) fn table_head(&mut self) -> Handle {
        self.identity(5, Handle::NONE, &["AcDbSymbolTable"])
    }

    fn identity(&mut self, handle_code: u16, owner: Handle, classes: &[&str]) -> Handle {
        self.handles += 1;
        let handle = Handle(self.handles);
        self.tag(handle_code, handle);
        self.tag(330, owner);
        for class in classes {
            self.tag(100, class);
        }
        handle
    }

    pub(super) fn next_handle(&self) -> Handle {
        Handle(self.handles + 1)
    }

    pub(super) fn append(&mut self, other: Self) {
        self.text.push_str(&other.text);
    }

    pub(super) fn into_bytes(self) -> Vec<u8> {
        self.text.into_bytes()
    }
}
