//! Keeps account of what the model refuses. It is left out, like everything that has no place there (D48).

use std::{fmt::Display, sync::Arc};

use super::items::Found;
use crate::LeftOut;

/// Beyond this number, further reasons share one entry, so that a strange file cannot make the list endless.
const MAX_ENTRIES: usize = 100;

pub struct Refusals<'f> {
    file: &'f str,
    entries: Vec<LeftOut>,
}

impl<'f> Refusals<'f> {
    pub fn new(file: &'f str) -> Self {
        Self { file, entries: Vec::new() }
    }

    /// Those that pass the check. `what` names them in the list.
    pub fn sorted_out<T, E: Display>(
        &mut self,
        items: Vec<Found<T>>,
        what: &str,
        check: impl Fn(&T) -> Result<(), E>,
    ) -> Vec<T> {
        let passes = |Found { item, line }: Found<T>| match check(&item) {
            Ok(()) => Some(item),
            Err(reason) => {
                self.add(format!("{what}: {reason}"), line);
                None
            }
        };
        items.into_iter().filter_map(passes).collect()
    }

    fn add(&mut self, what: String, line: u32) {
        let has_place = self.entries.len() < MAX_ENTRIES || self.entries.iter().any(|entry| entry.what == what);
        let what = if has_place { what } else { "further things that allsmith refuses".to_owned() };
        match self.entries.iter_mut().find(|entry| entry.what == what) {
            Some(entry) => {
                entry.count += 1;
                entry.line = entry.line.min(line);
            }
            None => self.entries.push(LeftOut { file: self.file.to_owned(), what, count: 1, line }),
        }
    }

    pub fn into_list(self) -> Vec<LeftOut> {
        self.entries
    }
}

pub fn shared<T>(items: Vec<T>) -> Vec<Arc<T>> {
    items.into_iter().map(Arc::new).collect()
}
