//! Keeps account of what is lost while the sheets are put together (D48).

use std::collections::{BTreeMap, BTreeSet};

use crate::{LeftOut, reader::List};

/// Beyond this number, the losses of a file share one entry, so that a strange file cannot make the list endless.
const MAX_ENTRIES: usize = 100;

/// Where something stands in its file: the line, and the number of the item among all of the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Origin {
    pub line: u32,
    pub item: u32,
}

/// Counts the items of a file.
#[derive(Default)]
pub(super) struct Numbers(u32);

impl Numbers {
    pub fn next(&mut self, list: &List<'_, '_>) -> Origin {
        self.0 += 1;
        Origin { line: list.line(), item: self.0 }
    }
}

/// A file can stand for many sheets, but what is lost of it counts once.
#[derive(Default)]
pub(super) struct Losses<'a>(BTreeMap<&'a str, BTreeMap<String, BTreeSet<Origin>>>);

impl<'a> Losses<'a> {
    pub fn add(&mut self, file: &'a str, what: &str, origin: Origin) {
        let entries = self.0.entry(file).or_default();
        let has_place = entries.len() < MAX_ENTRIES || entries.contains_key(what);
        let what = if has_place { what } else { "further things that allsmith does not know" };
        match entries.get_mut(what) {
            Some(origins) => {
                origins.insert(origin);
            }
            None => {
                entries.insert(what.to_owned(), BTreeSet::from([origin]));
            }
        }
    }

    /// By file, and in the order in which they stand there.
    pub fn into_list(self) -> Vec<LeftOut> {
        let mut list = Vec::new();
        for (file, entries) in self.0 {
            let mut of_file: Vec<_> =
                entries.into_iter().filter_map(|(what, origins)| entry(file, what, &origins)).collect();
            of_file.sort_by_key(|entry| entry.line);
            list.append(&mut of_file);
        }
        list
    }
}

fn entry(file: &str, what: String, origins: &BTreeSet<Origin>) -> Option<LeftOut> {
    let count = u32::try_from(origins.len()).unwrap_or(u32::MAX);
    Some(LeftOut { file: file.to_owned(), what, count, line: origins.first()?.line })
}
