//! What `${NAME}` stands for in the texts of a board.

use std::{cell::Cell, collections::BTreeMap};

use allsmith_electronics_model::limits::MAX_TEXT_CHARS;

use crate::{
    KicadError,
    escapes::{GUARD, Stretch, stretches},
    reader::List,
};

/// A value can hold further variables. KiCad follows them about as far.
const MAX_PASSES: usize = 10;
/// Longer than any text that the model takes, whatever its letters are.
const MAX_BYTES: usize = 4 * MAX_TEXT_CHARS;
/// Of everything that something was put into, because many texts can use the same long value.
const MAX_BYTES_IN_ALL: usize = 50_000_000;
/// They mean the component inside a footprint, and are kept there.
const OF_COMPONENTS: [&str; 2] = ["REFERENCE", "VALUE"];

pub struct Variables<'s> {
    title_block: BTreeMap<String, String>,
    project: &'s BTreeMap<String, String>,
    /// KiCad's copy of those of the project, for boards that are opened alone.
    board: BTreeMap<String, String>,
    made: Cell<usize>,
}

impl<'s> Variables<'s> {
    pub fn new(project: &'s BTreeMap<String, String>) -> Self {
        // What a title block does not say is empty, and does not stay a variable.
        let named = ["TITLE", "REVISION", "ISSUE_DATE", "COMPANY"].map(str::to_owned);
        let comments = (1..=9).map(|number| format!("COMMENT{number}"));
        let title_block = named.into_iter().chain(comments).map(|name| (name, String::new())).collect();
        Self { title_block, project, board: BTreeMap::new(), made: Cell::new(0) }
    }

    pub fn read_title_block(&mut self, list: &mut List<'_, '_>) -> Result<(), KicadError> {
        while let Some(mut item) = list.next_list()? {
            let name = match item.name() {
                "title" => "TITLE".to_owned(),
                "rev" => "REVISION".to_owned(),
                "date" => "ISSUE_DATE".to_owned(),
                "company" => "COMPANY".to_owned(),
                "comment" => format!("COMMENT{}", item.word()?.raw()),
                _ => continue,
            };
            if let Some(value) = self.title_block.get_mut(&name) {
                *value = item.text()?.into_owned();
            }
        }
        Ok(())
    }

    /// `(property "NAME" "value")`
    pub fn read_property(&mut self, list: &mut List<'_, '_>) -> Result<(), KicadError> {
        let name = list.text()?.into_owned();
        self.board.insert(name, list.text()?.into_owned());
        Ok(())
    }

    /// The text with all that is known put in. A backslash that keeps something from being a variable stays in front of
    /// it.
    pub fn fill_in(&self, text: &str) -> String {
        let mut text = text.to_owned();
        for _ in 0..MAX_PASSES {
            match self.replaced(&text) {
                Some(filled) if self.made.get() + filled.len() <= MAX_BYTES_IN_ALL => {
                    self.made.set(self.made.get() + filled.len());
                    text = filled;
                }
                _ => break,
            }
        }
        text
    }

    /// None when nothing in it is known, or when it would become too long.
    fn replaced(&self, text: &str) -> Option<String> {
        let mut filled = String::new();
        let mut has_changed = false;
        for stretch in stretches(text) {
            let mut rest = match stretch {
                Stretch::Open(text) => text,
                Stretch::Literal(text) => {
                    filled.push(GUARD);
                    filled.push_str(text);
                    continue;
                }
            };
            while let Some(start) = rest.find("${") {
                let inside = &rest[start + 2..];
                let known = inside.find('}').and_then(|end| Some((end, self.value(&inside[..end])?)));
                let (put_in, end) = known.map_or(("${", 0), |(end, value)| (value, end + 1));
                has_changed |= known.is_some();
                if filled.len() + start + put_in.len() > MAX_BYTES {
                    return None;
                }
                filled.extend([&rest[..start], put_in]);
                rest = &inside[end..];
            }
            filled.push_str(rest);
        }
        has_changed.then_some(filled)
    }

    fn value(&self, name: &str) -> Option<&str> {
        if OF_COMPONENTS.contains(&name) {
            return None;
        }
        let places = [&self.title_block, self.project, &self.board];
        places.into_iter().find_map(|values| values.get(name)).map(String::as_str)
    }
}
