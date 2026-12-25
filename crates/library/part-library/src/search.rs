//! Finds items by words from their names, descriptions and keywords.

use std::collections::BTreeSet;

use allsmith_electronics_model::LibraryRef;

use crate::{Entry, Query, SearchPage, packed::Library};

const PAGE: usize = 50;

/// All items of one kind in the order of their names, prepared for being looked through.
#[derive(Debug)]
pub struct Catalog {
    cards: Vec<Card>,
}

/// One item. All texts are in small letters.
#[derive(Debug)]
struct Card {
    /// Positions of the library, and of the item in it.
    library: usize,
    item: usize,
    /// `library:name`, the description and the keywords, each on a line of its own.
    text: String,
    /// The plain words of the library and of the name.
    reference: String,
    /// Where the name begins in `reference`.
    name_start: usize,
    description_length: usize,
}

impl Catalog {
    pub fn new(libraries: &[Library]) -> Self {
        let mut cards = Vec::with_capacity(libraries.iter().map(|library| library.items.len()).sum());
        for (at, library) in libraries.iter().enumerate() {
            cards.extend((0..library.items.len()).map(|item| Card::new(library, at, item)));
        }
        cards.sort_by_cached_key(|card| libraries[card.library].items[card.item].name.to_lowercase());
        Self { cards }
    }
}

/// Each catalog comes with the libraries that it was made from. Of those that fit equally well, the ones of the first
/// catalog come first.
pub fn page(catalogs: &[(&Catalog, &[Library])], query: &Query) -> SearchPage {
    let wanted = Wanted::new(&query.text);
    let mut found: Vec<(Rank, usize, usize)> = Vec::new();
    for (place, (catalog, _)) in catalogs.iter().enumerate() {
        let cards = catalog.cards.iter().enumerate();
        found.extend(cards.filter_map(|(at, card)| Some((wanted.rank(card)?, place, at))));
    }
    found.sort_unstable();
    let page = found.iter().skip((query.page as usize).saturating_mul(PAGE)).take(PAGE);
    let entry = |(_, place, at): &(_, usize, usize)| {
        let (catalog, libraries) = catalogs[*place];
        catalog.cards[*at].entry(libraries)
    };
    SearchPage { entries: page.map(entry).collect(), total: u32::try_from(found.len()).unwrap_or(u32::MAX) }
}

impl Card {
    fn new(library: &Library, at: usize, item: usize) -> Self {
        let found = &library.items[item];
        let mut reference = plain(&library.name) + " ";
        let name_start = reference.len();
        reference += &plain(&found.name);
        let text = format!("{}:{}\n{}\n{}", library.name, found.name, found.description, found.keywords);
        let description_length = found.description.len();
        Self { library: at, item, text: text.to_lowercase(), reference, name_start, description_length }
    }

    fn entry(&self, libraries: &[Library]) -> Entry {
        let library = &libraries[self.library];
        let item = &library.items[self.item];
        Entry {
            name: LibraryRef::new(&library.name, &item.name),
            description: item.description.clone(),
            pins: item.pins,
        }
    }
}

/// The smaller, the better it fits. The first number counts most.
type Rank = (usize, usize, usize);

/// What a query asks for. All texts are in small letters.
struct Wanted {
    words: BTreeSet<String>,
    /// The whole query in plain words.
    plain: String,
    plain_words: BTreeSet<String>,
}

impl Wanted {
    fn new(text: &str) -> Self {
        let words = |text: &str| text.split_whitespace().map(str::to_owned).collect();
        let plain = plain(text);
        Self { words: words(&text.to_lowercase()), plain_words: words(&plain), plain }
    }

    /// None when a word is found nowhere.
    fn rank(&self, card: &Card) -> Option<Rank> {
        if !self.words.iter().all(|word| card.text.contains(word)) {
            return None;
        }
        let name = &card.reference[card.name_start..];
        if self.plain == name || self.plain == card.reference {
            return Some((0, 0, 0));
        }
        // The name of a library alone says little about the parts in it.
        let reaches_name = self.plain.len() > card.name_start;
        if name.starts_with(&self.plain) || (reaches_name && card.reference.starts_with(&self.plain)) {
            return Some((1, 0, 0));
        }
        let distances = self.plain_words.iter().map(|wanted| distance(wanted, name));
        let total = distances.clone().sum();
        if distances.max().is_none_or(|worst| worst < NOT_AT_A_BEGINNING) {
            return Some((2, total, 0));
        }
        Some(match self.plain_words.iter().filter(|word| !name.contains(*word)).count() {
            0 => (3, total, 0),
            // Of the parts that only mention a word, general ones have the shortest descriptions.
            missing => (3 + missing, total, card.description_length),
        })
    }
}

const NOT_AT_A_BEGINNING: usize = 2;

/// 0 when the name has the wanted word, 1 when one of its words begins like it. In `R_0603_1608Metric`, 0603 is the
/// size that people ask for, but not in `R_0201_0603Metric`.
fn distance(wanted: &str, name: &str) -> usize {
    let words = name.split(' ').filter_map(|word| word.strip_prefix(wanted));
    words.map(|rest| usize::from(!rest.is_empty())).min().unwrap_or(NOT_AT_A_BEGINNING)
}

/// The letters and digits of a text in small letters, with one blank in place of everything between them.
fn plain(text: &str) -> String {
    let text = text.to_lowercase();
    let words: Vec<_> = text.split(|sign: char| !sign.is_alphanumeric()).filter(|word| !word.is_empty()).collect();
    words.join(" ")
}
