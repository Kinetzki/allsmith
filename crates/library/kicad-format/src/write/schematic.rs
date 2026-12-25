//! The files of a circuit, one for each page.

mod boxes;
mod connections;
mod homeless;
mod lines;
mod links;
mod page;
mod placed;
mod places;
mod sheet;
mod standing;

use std::collections::BTreeMap;

use allsmith_electronics_model::PageId;
use allsmith_electronics_state::CircuitState;

pub(super) use sheet::Sheet;

use super::{board::ComponentLinks, names::Names};
use crate::left_out::LeftOuts;
use standing::{Gatherer, Standing};

pub(super) struct Schematic<'a> {
    pub sheets: Vec<Sheet<'a>>,
    /// Name, text and what is not in it, in the order of the pages.
    pub files: Vec<(String, (String, LeftOuts))>,
    /// For the board.
    pub links: ComponentLinks,
}

pub(super) fn write<'a>(state: &'a CircuitState, names: &Names) -> Schematic<'a> {
    let sheets = sheet::sheets(&state.circuit, &names.project);
    let file = sheets.first().map(|sheet| sheet.file.clone()).unwrap_or_default();
    let (standing, mut unplaced) = Gatherer { state, names, left_out: LeftOuts::default(), file }.gather();
    let mut on_pages: BTreeMap<PageId, Vec<&Standing>> = BTreeMap::new();
    for one in &standing {
        on_pages.entry(one.place.page).or_default().push(one);
    }
    let mut files = Vec::with_capacity(sheets.len());
    for sheet in &sheets {
        let of_page = on_pages.get(&sheet.page.id).map_or(&[][..], Vec::as_slice);
        let dots = state.netlist.dots.get(&sheet.page.id).map_or(&[][..], Vec::as_slice);
        let (text, mut left_out) = page::write(sheet, &sheets, of_page, dots, names);
        left_out.append(&std::mem::take(&mut unplaced));
        files.push((sheet.file.clone(), (text, left_out)));
    }
    let links = links::links(&standing, &sheets, &state.netlist);
    Schematic { sheets, files, links }
}
