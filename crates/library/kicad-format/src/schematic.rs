//! Reads schematics. Every sheet becomes a page of one circuit, and one that is used three times becomes three (D41).

mod bodies;
mod component;
mod components;
mod copies;
mod field;
mod file;
mod label;
mod line;
mod losses;
mod nets;
mod pages;
mod paper;
mod placed;
mod places;
mod references;
mod sheet;
mod simulation;
mod stock;
mod texts;
mod tree;
mod variables;
mod wiring;

#[cfg(test)]
mod tests;

use std::{collections::BTreeMap, mem::take, sync::Arc};

use allsmith_electronics_model::{
    Circuit, CircuitId, ComponentId, LibraryRef, Page, PageId, SimulationModel, Symbol, TextPlace,
};

use crate::{
    KicadError, ModelFiles, Reading,
    settings::{Settings, TopSheet},
    simulation::Workbook,
};
use components::Gatherer;
pub(crate) use file::SheetFile;
use losses::Losses;
pub(crate) use paper::{MIN_SIDE, name_of as paper_of};
pub(crate) use placed::is_free_name;
pub(crate) use places::{GRID, upper_edge};
use simulation::Simulation;
use tree::Tree;
use wiring::Use;

pub(crate) struct Schematic {
    pub circuit: Circuit,
    pub symbols: Vec<Symbol>,
    /// What a board calls each component: the ids of its sheets and of one of its units, such as `/1a2b…/3c4d…`.
    /// A component with several units has one path for each.
    pub paths: BTreeMap<String, ComponentId>,
    /// The footprint that each component names.
    pub footprints: BTreeMap<ComponentId, LibraryRef>,
    pub models: Vec<SimulationModel>,
}

/// Where the reference and the value of a unit stand, as seen from its symbol.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct UnitTexts {
    pub reference: TextPlace,
    pub value: TextPlace,
}

/// The path, seen from the folder of the project, of a file that another one names. One that leads elsewhere stays as
/// it is.
pub(crate) fn beside(file: &str, named: &str) -> String {
    let path = named.replace('\\', "/");
    let is_absolute = path.starts_with('/') || path.split('/').next().is_some_and(|first| first.contains(':'));
    if is_absolute {
        return named.to_owned();
    }
    let folder = file.rsplit_once('/').map_or("", |(folder, _)| folder);
    let mut parts: Vec<&str> = Vec::new();
    for part in folder.split('/').chain(path.split('/')) {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    parts.join("/")
}

/// `project` is the name under which the files keep the references of its components. `files` go by their paths from
/// the folder of the project. One that is missing there is passed over. `tops` counts, not what the settings name.
pub(crate) fn assemble<'a>(
    project: &str,
    tops: &'a [TopSheet],
    files: &'a BTreeMap<String, SheetFile>,
    settings: &'a Settings,
    workbook: Option<&'a Workbook>,
    models: ModelFiles<'a>,
) -> Result<Reading<Schematic>, KicadError> {
    let tree = Tree::new(tops, files, settings)?;
    let order = pages::order(&tree.sheets);
    let names = pages::names(&tree.sheets, &order);
    let ids: Vec<PageId> = names.iter().map(|_| PageId::new()).collect();
    let mut losses = Losses::default();
    tree.note_open_names(&mut losses);
    let mut words = texts::words(&tree);
    let mut simulation = Simulation::new(&tree, &order, &words, workbook, models, &mut losses);
    let mut schematic = Schematic {
        circuit: Circuit::new(CircuitId::new(), project, Vec::new()),
        symbols: Vec::new(),
        paths: BTreeMap::new(),
        footprints: BTreeMap::new(),
        models: Vec::new(),
    };
    let mut gatherer = Gatherer { tree: &tree, project, pages: &ids, losses: &mut losses, simulation: &mut simulation };
    let standing = gatherer.gather(&order, &mut schematic)?;
    let mut nets = nets::find(&tree, &standing, &names, &order, &mut losses)?;
    schematic.models = simulation.finish(&mut schematic.circuit, &standing, &mut nets, &mut losses);
    let Circuit { pages, components, .. } = &mut schematic.circuit;
    let references: Vec<&str> = components.iter().map(|component| component.reference.as_str()).collect();
    let (mut drafts, uses) = wiring::draw(&tree, &standing, &order, &references, nets, &mut losses)?;
    for Use { component, number, usage } in uses {
        if let Some(component) = components.get_mut(component) {
            Arc::make_mut(component).pins.insert(number, usage);
        }
    }
    for index in order {
        let mut page = Page::new(ids[index], names[index].clone());
        page.size = tree.sheets[index].file.size;
        page.texts = texts::page_texts(&tree, index, take(&mut words[index]), &mut losses);
        drafts[index].fill(&mut page);
        pages.push(page.into());
    }
    Ok(Reading { item: schematic, left_out: losses.into_list() })
}
