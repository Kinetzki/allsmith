use std::borrow::Cow;

use crate::escapes;

const SHOWN_CHARS: usize = 40;

/// A word without brackets, or a text in quotes.
#[derive(Clone, Copy)]
pub(crate) struct Word<'a> {
    /// What stands between the quotes, when there are any.
    pub(super) raw: &'a str,
    pub(super) start: usize,
    pub(super) is_quoted: bool,
    pub(super) has_escapes: bool,
}

impl<'a> Word<'a> {
    pub fn raw(self) -> &'a str {
        self.raw
    }

    /// Whether this is one of KiCad's own words, and not a text that happens to read the same.
    pub fn is(self, keyword: &str) -> bool {
        !self.is_quoted && self.raw == keyword
    }

    /// As a person reads it: without KiCad's escapes.
    pub fn text(self) -> Cow<'a, str> {
        match self.unquoted() {
            Cow::Borrowed(text) => escapes::plain(text),
            Cow::Owned(text) => Cow::Owned(escapes::plain(&text).into_owned()),
        }
    }

    /// The same of a text from which KiCad cuts off the blanks at its ends.
    pub fn trimmed_text(self) -> String {
        escapes::plain(escapes::trimmed(&self.unquoted())).into_owned()
    }

    /// The name of a symbol or footprint, without the library that KiCad puts in front of it in projects.
    pub fn item_name(self) -> String {
        let name = self.unquoted();
        escapes::item_name(name.split_once(':').map_or(&*name, |(_, name)| name))
    }

    fn unquoted(self) -> Cow<'a, str> {
        if self.has_escapes { Cow::Owned(escapes::without_backslashes(self.raw)) } else { Cow::Borrowed(self.raw) }
    }
}

/// For messages, where a long text would hide what they say.
pub(crate) fn shortened(text: &str) -> String {
    match text.char_indices().nth(SHOWN_CHARS) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
    }
}
