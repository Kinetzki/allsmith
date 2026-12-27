//! Finds out which symbols on the sheets are units of the same component.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use allsmith_electronics_model::{PageId, Pin, Symbol, SymbolId, SymbolKind};

use super::{
    Schematic,
    component::Draft,
    copies::Copy,
    file::SheetFile,
    losses::Losses,
    placed::{PlacedSymbol, VALUE},
    references::{References, instance, is_open, prefix},
    simulation::Simulation,
    stock::Stock,
    tree::Tree,
};
use crate::{KicadError, escapes::unguarded};

/// A symbol that stands on a sheet.
#[derive(Clone)]
pub(super) struct Standing<'a> {
    pub sheet: usize,
    pub file: &'a SheetFile,
    pub placed: &'a PlacedSymbol,
    pub copy: &'a Copy,
    pub part: Arc<Symbol>,
    pub role: Role,
}

#[derive(Clone)]
pub(super) enum Role {
    Unit {
        /// Its index among the components of the circuit.
        component: usize,
        /// Counted from 1.
        number: u16,
    },
    /// A supply symbol, and what is written at it.
    Supply(String),
}

impl Standing<'_> {
    /// Those that stand on the sheet with it. All units of a supply symbol stand together in our model.
    pub fn pins(&self) -> impl Iterator<Item = &Pin> {
        let units = match self.role {
            Role::Unit { number, .. } => {
                self.part.units.get(usize::from(number).wrapping_sub(1)).map(std::slice::from_ref)
            }
            Role::Supply(_) => Some(self.part.units.as_slice()),
        };
        units.unwrap_or_default().iter().flat_map(|unit| &unit.pins)
    }

    /// Which unit of its symbol this is.
    pub fn number(&self) -> u16 {
        match self.role {
            Role::Unit { number, .. } => number,
            Role::Supply(_) => 1,
        }
    }
}

/// A symbol that is no supply symbol, and what it is called on its sheet.
struct Named<'a> {
    standing: Standing<'a>,
    reference: String,
    unit: u32,
}

pub(super) struct Gatherer<'t, 'a> {
    pub tree: &'t Tree<'a>,
    pub project: &'t str,
    /// Of each sheet.
    pub pages: &'t [PageId],
    pub losses: &'t mut Losses<'a>,
    pub simulation: &'t mut Simulation<'a>,
}

impl<'a> Gatherer<'_, 'a> {
    /// Puts the components into the schematic and returns all symbols that stand on its pages, sheet by sheet. `order`
    /// is that of the pages: where two components have the same reference, the one on the first page keeps it.
    pub fn gather(&mut self, order: &[usize], schematic: &mut Schematic) -> Result<Vec<Standing<'a>>, KicadError> {
        let mut stock = Stock::new();
        let mut standing = Vec::new();
        let mut named = Vec::new();
        for sheet in order {
            let Some(file) = self.tree.sheets.get(*sheet).map(|sheet| sheet.file) else { continue };
            for placed in &file.symbols {
                match stock.symbol(file, placed)? {
                    Ok((part, copy)) if part.kind == SymbolKind::Supply => {
                        let text = self.tree.shown(*sheet, placed, "", placed.text(VALUE), self.losses);
                        let role = Role::Supply(text);
                        standing.push(Standing { sheet: *sheet, file, placed, copy, part, role });
                    }
                    Ok((part, copy)) => {
                        let role = Role::Unit { component: 0, number: 0 };
                        let standing = Standing { sheet: *sheet, file, placed, copy, part, role };
                        named.push(self.named(standing));
                    }
                    Err(reason) => self.losses.add(&file.name, &reason, placed.origin),
                }
            }
        }
        for draft in self.drafts(named) {
            standing.extend(draft.complete(self, schematic));
        }
        let used: BTreeSet<SymbolId> = standing.iter().map(|symbol| symbol.part.id).collect();
        schematic.symbols = stock.into_symbols().filter(|symbol| used.contains(&symbol.id)).collect();
        standing.sort_by_key(|symbol| (symbol.sheet, symbol.placed.origin));
        Ok(standing)
    }

    fn named(&self, standing: Standing<'a>) -> Named<'a> {
        let path = self.tree.sheets.get(standing.sheet).map_or("", |sheet| &sheet.path);
        let (reference, unit) = instance(standing.placed, path, self.project);
        Named { reference: unguarded(reference), unit, standing }
    }

    /// Puts the units together that belong to one component.
    fn drafts(&mut self, named: Vec<Named<'a>>) -> Vec<Draft<'a>> {
        let mut references = References::new(named.iter().map(|symbol| symbol.reference.as_str()));
        let mut drafts: Vec<Draft> = Vec::new();
        let mut by_reference: BTreeMap<String, usize> = BTreeMap::new();
        for Named { mut standing, reference, unit } in named {
            let (file, origin) = (&standing.file.name, standing.placed.origin);
            let number = u16::try_from(unit).unwrap_or(0);
            if !(1..=standing.part.units.len()).contains(&usize::from(number)) {
                self.losses.add(file, "units that their symbol does not have", origin);
                continue;
            }
            standing.role = Role::Unit { component: 0, number };
            if !is_open(&reference) {
                let known = by_reference.entry(reference.to_lowercase()).or_insert(drafts.len());
                match drafts.get_mut(*known) {
                    None => {
                        drafts.push(Draft::new(reference, standing));
                        continue;
                    }
                    Some(draft) if draft.takes(&reference, &standing) => {
                        draft.add(standing);
                        continue;
                    }
                    Some(_) => {}
                }
            }
            self.losses.add(file, "references that were missing or taken and got a new number", origin);
            let letters = Some(prefix(&reference)).filter(|letters| !letters.is_empty());
            let reference = references.take_free(letters.unwrap_or(&standing.part.prefix));
            drafts.push(Draft::new(reference, standing));
        }
        drafts
    }
}
