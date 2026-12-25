//! What is drawn on the pages of a circuit.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use allsmith_doc_checks::{Check, Identified, Within, invalid, unique_ids};

use super::items::none_left;
use crate::{Catalog, Label, Page, PageText, Supply, SymbolKind, Wire, check};

/// One kind of thing that stands on pages.
pub trait Mark: Identified + Clone {
    const LIST: &'static str;
    fn check(&self) -> Check;
    fn on(page: &Page) -> &Vec<Arc<Self>>;
    fn on_mut(page: &mut Page) -> &mut Vec<Arc<Self>>;
}

macro_rules! marks {
    ($($kind:ty, $list:ident, $check:path;)+) => {$(
        impl Mark for $kind {
            const LIST: &'static str = stringify!($list);
            fn check(&self) -> Check {
                $check(self)
            }
            fn on(page: &Page) -> &Vec<Arc<Self>> {
                &page.$list
            }
            fn on_mut(page: &mut Page) -> &mut Vec<Arc<Self>> {
                &mut page.$list
            }
        }
    )+};
}

marks! {
    Wire, wires, check::wire;
    Label, labels, check::label;
    Supply, supplies, check::supply;
    PageText, texts, check::page_text;
}

/// New ones come last, the others take the place of the one with their id, which can have stood on another page.
pub fn draw<M: Mark>(pages: &mut [Arc<Page>], page: usize, marks: &[M]) -> Check {
    if marks.is_empty() {
        return Ok(());
    }
    unique_ids(M::LIST, marks)?;
    for (index, mark) in marks.iter().enumerate() {
        mark.check().within_item(M::LIST, index)?;
    }
    let ids: BTreeSet<M::Id> = marks.iter().map(Identified::id).collect();
    for (_, other) in pages.iter_mut().enumerate().filter(|(index, _)| *index != page) {
        if M::on(other).iter().any(|mark| ids.contains(&mark.id())) {
            M::on_mut(Arc::make_mut(other)).retain(|mark| !ids.contains(&mark.id()));
        }
    }
    let page = Arc::make_mut(&mut pages[page]);
    let list = M::on_mut(page);
    let known: BTreeMap<M::Id, usize> = list.iter().zip(0..).map(|(mark, place)| (mark.id(), place)).collect();
    for mark in marks {
        match known.get(&mark.id()) {
            Some(place) => list[*place] = Arc::new(mark.clone()),
            None => list.push(Arc::new(mark.clone())),
        }
    }
    check::counts_of_page(page)
}

pub fn delete<M: Mark>(pages: &mut [Arc<Page>], ids: &[M::Id]) -> Check {
    let mut wanted: BTreeSet<M::Id> = ids.iter().copied().collect();
    for page in pages {
        if M::on(page).iter().any(|mark| wanted.contains(&mark.id())) {
            M::on_mut(Arc::make_mut(page)).retain(|mark| !wanted.remove(&mark.id()));
        }
    }
    none_left::<M>(&wanted)
}

/// A supply that was there before may keep a symbol that the project lacks (A168).
pub fn supply_symbols(pages: &[Arc<Page>], catalog: Catalog, supplies: &[Supply]) -> Check {
    for (index, supply) in supplies.iter().enumerate() {
        let mut known = pages.iter().flat_map(|page| &page.supplies);
        if known.any(|known| known.id == supply.id && known.symbol == supply.symbol) {
            continue;
        }
        if catalog.symbol(supply.symbol)?.kind != SymbolKind::Supply {
            return Err(invalid(format!("supplies[{index}].symbol"), "is not a supply symbol"));
        }
    }
    Ok(())
}
