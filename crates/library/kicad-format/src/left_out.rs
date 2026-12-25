//! Keeps account of what allsmith leaves out of a file (D48).

use crate::{
    KicadError, LeftOut,
    escapes::{Stretch, stretches},
    reader::{List, shortened},
};

/// Beyond this number, unknown contents share one entry, so that a strange file cannot make the list endless.
const MAX_ENTRIES: usize = 100;

/// What KiCad shows in its editors for symbols and footprints only.
pub(crate) const PRIVATE: &str = "private contents";

#[derive(Debug, Default)]
pub(crate) struct LeftOuts(Vec<LeftOut>);

impl LeftOuts {
    pub fn add(&mut self, what: &str, list: &List<'_, '_>) {
        self.count(what, list.file(), || list.line());
    }

    /// For what `file`, which is being written, has no place for. There is no line to name.
    pub fn add_unwritten(&mut self, what: &str, file: &str) {
        self.count(what, file, || 0);
    }

    fn count(&mut self, what: &str, file: &str, line: impl FnOnce() -> u32) {
        match self.0.iter_mut().find(|entry| entry.what == what) {
            Some(entry) => entry.count += 1,
            None => self.0.push(LeftOut { file: file.to_owned(), what: what.to_owned(), count: 1, line: line() }),
        }
    }

    /// For a mark that changes nothing unless it is set.
    pub fn add_if_set(&mut self, what: &str, list: &mut List<'_, '_>) -> Result<(), KicadError> {
        if list.yes()? {
            self.add(what, list);
        }
        Ok(())
    }

    /// For a text in which KiCad would replace more than `known`, such as `${DATASHEET}` or `@{1 + 1}`, or in which it
    /// takes one of the known for nothing but text, which only a backslash in front of it tells.
    pub fn add_variables(&mut self, text: &str, known: &[&str], list: &List<'_, '_>) {
        let has_unknown = |stretch: Stretch<'_>| match stretch {
            Stretch::Literal(text) => known.iter().any(|variable| text.contains(variable)),
            Stretch::Open(text) => {
                let mut variables = text.match_indices("${").chain(text.match_indices("@{"));
                variables.any(|(at, _)| !known.iter().any(|variable| text[at..].starts_with(variable)))
            }
        };
        if stretches(text).into_iter().any(has_unknown) {
            self.add("text variables", list);
        }
    }

    /// For what allsmith has no word for.
    pub fn add_unknown(&mut self, list: &List<'_, '_>) {
        let what = format!("unknown contents `{}`", shortened(list.name()));
        let has_place = self.0.len() < MAX_ENTRIES || self.0.iter().any(|entry| entry.what == what);
        self.add(if has_place { &what } else { "further unknown contents" }, list);
    }

    pub fn append(&mut self, others: &Self) {
        for other in &others.0 {
            match self.0.iter_mut().find(|entry| entry.what == other.what) {
                Some(entry) => {
                    entry.count += other.count;
                    entry.line = entry.line.min(other.line);
                }
                None => self.0.push(other.clone()),
            }
        }
    }

    /// In the order in which they stand in the file.
    pub fn into_list(mut self) -> Vec<LeftOut> {
        self.0.sort_by_key(|entry| entry.line);
        self.0
    }
}
