//! The files of a circuit: one for each page, and those with its simulation models.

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

use super::{board::ComponentLinks, names::Names, simulation::Simulation};
use crate::left_out::LeftOuts;
use standing::{Gathered, Gatherer, Standing};

pub(super) struct Schematic<'a> {
    pub sheets: Vec<Sheet<'a>>,
    /// Name, text and what is not in it. Those of the pages come first, in their order.
    pub files: Vec<(String, (String, LeftOuts))>,
    /// For the board.
    pub links: ComponentLinks,
}

pub(super) fn write<'a>(state: &'a CircuitState, names: &Names) -> Schematic<'a> {
    let sheets = sheet::sheets(&state.circuit, &names.project);
    let file = sheets.first().map(|sheet| sheet.file.clone()).unwrap_or_default();
    let simulation = Simulation::new(state, &names.project);
    let gatherer = Gatherer { state, names, simulation, left_out: LeftOuts::default(), file };
    let Gathered { standing, left_out: mut unplaced, simulation } = gatherer.gather();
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
    files.extend(simulation.into_files().into_iter().map(|(path, text)| (path, (text, LeftOuts::default()))));
    let links = links::links(&standing, &sheets, &state.netlist);
    Schematic { sheets, files, links }
}
