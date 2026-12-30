//! Copies things on pages, with what connects them.

use std::{
    collections::{BTreeMap, BTreeSet},
    iter,
    sync::Arc,
};

use allsmith_doc_model::DocError;
use allsmith_electronics_model::{
    Bounds, Catalog, Circuit, CircuitEdit, Component, ComponentId, Label, LabelId, MarkId, NetName, Page, PageId,
    PageText, Point, Supply, SupplyId, Turn, UnitPlace, Wire, WireId, reading_order,
};
use allsmith_electronics_state::Netlist;

use super::{
    Draft,
    moves::{reason, shift, things},
    picked::Picked,
};
use crate::{
    DraftError, ItemName, Parts,
    error::{invalid, renamed},
    field::Field,
    moving::{self, Drawn, Shift},
    numbering::{FreeNumbers, prefix},
    pins::unit_of,
    placing::{new_page, taken},
    sheet::{Sheet, down_to_grid, moved},
    touch::{Owner, What},
};

/// Where copies go: first turned and mirrored around a point, then moved.
pub(super) struct Goal {
    pub page: Option<PageId>,
    /// To the nearest free place without it.
    pub by: Option<Point>,
    pub turn: Turn,
    pub mirrored: bool,
    pub around: Option<Point>,
}

/// The new components, each with the id of its original and in the order of the originals. They have no units yet.
type Copies = Vec<(ComponentId, Component)>;

/// Pins that a net still has to be written at, because the copy of what connects the originals is missing.
type Links = Vec<(What, NetName)>;

impl<P: Parts> Draft<'_, P> {
    pub(super) fn duplicate(
        &mut self,
        path: &str,
        names: &[ItemName],
        goal: &Goal,
    ) -> Result<(), DraftError<P::Error>> {
        if let Some(page) = goal.page {
            self.page(path, page)?;
        }
        let mut picked = self.picked_from_pages(path, names)?;
        if !picked.take_captions().is_empty() {
            let reason = "must not name a reference or value alone, because these belong to their symbol";
            return Err(invalid(format!("{path}.items"), reason).into());
        }
        let whole = std::mem::take(&mut picked.components);
        let copies = self.copies(&picked, &whole);
        let place = format!("{path}.{}", if goal.by.is_some() { "by" } else { "items" });
        for (from, mut picked) in self.by_page(picked)?.into_iter().filter(|(_, picked)| !picked.is_empty()) {
            let whole: Vec<_> = picked.units.iter().filter(|(id, _)| whole.contains(id)).copied().collect();
            let whole = Picked { units: whole.into_iter().collect(), ..Picked::default() };
            if !whole.is_empty() {
                self.take_along(from, &mut picked);
            }
            let mut to = goal.page.unwrap_or(from);
            let mut shift = shift(path, goal.by.unwrap_or_default(), goal.turn, goal.mirrored, goal.around)?;
            if goal.by.is_none() {
                let block = Block::new(self.editor.circuit(), &copies, &picked, &shift, [from, to]);
                let (page, by) = self.find_room(&block.circuit, from)?;
                to = page;
                shift = shift.then(by);
            }
            let block = Block::new(self.editor.circuit(), &copies, &picked, &shift, [from, to]);
            let links = self.missing_links(from, &whole, &block, &copies);
            self.put(&place, &block, to)?;
            for (pin, net) in links {
                self.connect_pin(&place, pin, &self.called_copy(&block, pin), &net)?;
            }
        }
        Ok(())
    }

    /// Numbered in the order of the originals. Names at pins that no copied unit shows are left out, unless the
    /// component is copied as a whole.
    fn copies(&self, picked: &Picked, whole: &BTreeSet<ComponentId>) -> Copies {
        let ids: BTreeSet<ComponentId> = picked.units.iter().map(|(component, _)| *component).collect();
        let mut originals: Vec<&Arc<Component>> = ids.iter().filter_map(|id| self.editor.component(*id)).collect();
        originals.sort_by_cached_key(|component| reading_order(&component.reference));
        let components = self.editor.circuit().components.iter();
        let mut numbers = FreeNumbers::besides(components.map(|component| &*component.reference));
        let copies = originals.into_iter().map(|original| {
            let mut copy = Component {
                id: ComponentId::new(),
                reference: numbers.take(prefix(&original.reference)),
                units: Vec::new(),
                ..Component::clone(original)
            };
            if !whole.contains(&original.id) {
                let symbol = self.copies.catalog().symbol(original.symbol).ok();
                let units = original.units.iter().filter(|place| picked.units.contains(&(original.id, place.unit)));
                let units = units.filter_map(|place| unit_of(symbol?, place.unit));
                let shown: BTreeSet<&String> = units.flat_map(|unit| unit.pins.iter().map(|pin| &pin.number)).collect();
                copy.pins.retain(|number, _| shown.contains(number));
            }
            (original.id, copy)
        });
        copies.collect()
    }

    /// Adds what is drawn only for these things.
    fn take_along(&mut self, page: PageId, picked: &mut Picked) {
        let Some(field) = self.field(page) else { return };
        let things = things(field, picked);
        for index in Drawn::around(field, &things).drawn_for(field, &things) {
            match field.thing(index).what {
                What::Wire(id) => picked.wires.extend([id]),
                What::Label(id) => picked.labels.extend([id]),
                What::Supply { id, .. } => picked.supplies.extend([id]),
                What::Pin { .. } => {}
            }
        }
    }

    /// The nearest room for all that a block has on its page: there, otherwise on the first page that has any,
    /// otherwise on a new one like that of the originals.
    fn find_room(&mut self, block: &Circuit, from: PageId) -> Result<(PageId, Point), DocError> {
        let circuit = self.editor.circuit();
        let catalog = self.copies.catalog();
        let Some(page) = block.pages.first() else { return Ok((from, Point::ORIGIN)) };
        // Whatever is open there may still get a name.
        let own = taken(page, block, catalog, &Netlist::default());
        let bounds = own.iter().map(|taken| taken.bounds()).reduce(Bounds::and);
        let Some(bounds) = bounds else { return Ok((page.id, Point::ORIGIN)) };
        let corner = Point::nm(down_to_grid(bounds.min.x), down_to_grid(bounds.min.y));
        let cell = moved(bounds, -corner);
        for page in circuit.page(page.id).into_iter().chain(&circuit.pages) {
            let sheet = Sheet::new(page.size, taken(page, circuit, catalog, self.nets.before()));
            if let Some(place) = sheet.nearest(cell, corner) {
                return Ok((page.id, place - corner));
            }
        }
        let mut page = new_page(&circuit.pages);
        page.size = circuit.page(from).map_or(page.size, |page| page.size);
        let place = Sheet::new(page.size, Vec::new()).nearest(cell, corner).unwrap_or(corner);
        let id = page.id;
        self.edit(CircuitEdit::AddPage { page })?;
        Ok((id, place - corner))
    }

    /// For each net of the originals: if the drawing of the copies does not give it its name, or does not hold it
    /// together, one pin of each piece with the name that it needs.
    fn missing_links(&mut self, page: PageId, whole: &Picked, block: &Block, copies: &Copies) -> Links {
        let own = block.field(self.copies.catalog());
        let copied = Drawn::around(&own, &own.all().collect());
        let copy_of: BTreeMap<_, _> = copies.iter().map(|(original, copy)| (*original, copy.id)).collect();
        let Some(field) = self.field(page) else { return Links::new() };
        let pins = things(field, whole);
        let drawn = Drawn::around(field, &pins);
        // The pieces of each net, each with its first pin.
        let mut nets: BTreeMap<usize, BTreeMap<usize, What>> = BTreeMap::new();
        for index in pins {
            let What::Pin { component, unit, pin } = field.thing(index).what else { continue };
            let Some(component) = copy_of.get(&component).copied() else { continue };
            let copy = What::Pin { component, unit, pin };
            let place = own.of(copy.owner()).iter().find(|index| own.thing(**index).what == copy);
            if let Some((net, piece)) = drawn.net(index).zip(place.and_then(|index| copied.net(*index))) {
                nets.entry(net).or_default().entry(piece).or_insert(copy);
            }
        }
        let names: BTreeMap<usize, NetName> =
            nets.keys().filter_map(|net| Some((*net, drawn.name_of(*net)?.clone()))).collect();
        let mut links = Links::new();
        for (net, pieces) in nets {
            let is_whole = pieces.len() < 2;
            let name = match names.get(&net) {
                None if !is_whole => self.new_name(pieces.values(), copies),
                name => name.cloned(),
            };
            let Some(name) = name else { continue };
            let nameless = pieces.into_iter().filter(|(piece, _)| copied.name_of(*piece).is_none());
            links.extend(nameless.map(|(_, pin)| (pin, name.clone())));
        }
        links
    }

    /// As a net is called that nobody has named: after one of its pins (A119).
    fn new_name<'p>(&self, pins: impl Iterator<Item = &'p What>, copies: &Copies) -> Option<NetName> {
        let names = pins.filter_map(|pin| {
            let What::Pin { component, unit, pin } = *pin else { return None };
            let (_, copy) = copies.iter().find(|(_, copy)| copy.id == component)?;
            let symbol = self.copies.catalog().symbol(copy.symbol).ok()?;
            let number = &unit_of(symbol, unit)?.pins.get(pin)?.number;
            Some(format!("Net-({}-Pad{number})", copy.reference))
        });
        let name = names.min_by_key(|name| reading_order(name))?;
        let numbered = (1..).map(|number: u32| format!("{name}_{number}"));
        let mut free = iter::once(name.clone()).chain(numbered).map(|name| NetName::new(&name));
        free.find(|name| self.nets.before().net(name).is_none())
    }

    fn put(&mut self, path: &str, block: &Block, to: PageId) -> Result<(), DocError> {
        let mut own = block.field(self.copies.catalog());
        let all = own.all().collect();
        let lifted = moving::lift(&mut own, &all, &Shift::none()).onto_other_page();
        let Some(field) = self.field(to) else { return Ok(()) };
        let moved = lifted.put_down(field);
        let moved = moved.map_err(|blocked| invalid(path, reason(blocked, |what| self.called_copy(block, what))))?;
        for component in &block.circuit.components {
            let edit = match self.editor.component(component.id) {
                Some(_) if component.units.is_empty() => continue,
                Some(known) => {
                    let units = known.units.iter().chain(&component.units).copied().collect();
                    CircuitEdit::SetUnits { component: component.id, units }
                }
                None => CircuitEdit::AddComponent { component: Component::clone(component) },
            };
            self.edit(edit).map_err(|error| renamed(error, |_| path.to_owned()))?;
        }
        for page in &block.circuit.pages {
            let Page { wires, labels, supplies, texts, .. } = Page::clone(page);
            if !(wires.is_empty() && labels.is_empty() && supplies.is_empty() && texts.is_empty()) {
                let wires = wires.iter().map(|wire| **wire).collect();
                let labels = labels.into_iter().map(Arc::unwrap_or_clone).collect();
                let supplies = supplies.into_iter().map(Arc::unwrap_or_clone).collect();
                let texts = texts.into_iter().map(Arc::unwrap_or_clone).collect();
                self.edit(CircuitEdit::Draw { page: to, wires, labels, supplies, texts })
                    .map_err(|error| renamed(error, |_| path.to_owned()))?;
            }
        }
        for (what, length) in moved.names {
            self.set_length(path, what, length)?;
        }
        Ok(())
    }

    /// After its original, because nobody knows the names of the copies yet.
    fn called_copy(&self, block: &Block, what: What) -> String {
        match block.original_of(what) {
            Some(original) => format!("the copy of {}", self.called(original)),
            None => self.called(what),
        }
    }
}

/// The copies of what was picked on one page, just as they will stand.
struct Block {
    /// With nothing else on its only page. It has all new components, also those with units only on other pages, so
    /// that whichever page comes first adds them in the order of the originals.
    circuit: Circuit,
    originals: BTreeMap<Owner, Owner>,
}

impl Block {
    fn new(circuit: &Circuit, copies: &Copies, picked: &Picked, shift: &Shift, [from, to]: [PageId; 2]) -> Self {
        let mut originals = BTreeMap::new();
        let mut page = Page::new(to, "");
        if let Some(sheet) = circuit.page(from) {
            for wire in sheet.wires.iter().filter(|wire| picked.wires.contains(&wire.id)) {
                let id = WireId::new();
                originals.insert(Owner::Wire(id), Owner::Wire(wire.id));
                page.wires.push(Arc::new(Wire { id, from: shift.point(wire.from), to: shift.point(wire.to) }));
            }
            for label in sheet.labels.iter().filter(|label| picked.labels.contains(&label.id)) {
                let id = LabelId::new();
                originals.insert(Owner::Label(id), Owner::Label(label.id));
                page.labels.push(Arc::new(Label { id, ..shift.label(label) }));
            }
            for supply in sheet.supplies.iter().filter(|supply| picked.supplies.contains(&supply.id)) {
                let id = SupplyId::new();
                originals.insert(Owner::Supply(id), Owner::Supply(supply.id));
                page.supplies.push(Arc::new(Supply { id, ..shift.supply(supply) }));
            }
            let texts = sheet.texts.iter().filter(|text| picked.texts.contains(&text.id));
            let texts = texts.map(|text| PageText {
                id: MarkId::new(),
                place: shift.text(text.place),
                ..PageText::clone(text)
            });
            page.texts = texts.map(Arc::new).collect();
        }
        let mut block = Circuit::new(circuit.id, "", vec![Arc::new(page)]);
        for (original, copy) in copies {
            let places = circuit.component(*original).into_iter().flat_map(|component| &component.units);
            let places = places.filter(|place| place.page == from && picked.units.contains(&(*original, place.unit)));
            let units = places.map(|place| UnitPlace { page: to, ..shift.unit(place) }).collect();
            originals.insert(Owner::Component(copy.id), Owner::Component(*original));
            block.components.push(Arc::new(Component { units, ..copy.clone() }));
        }
        Self { circuit: block, originals }
    }

    fn field(&self, catalog: Catalog) -> Field {
        Field::new(&self.circuit, catalog, &self.circuit.pages[0])
    }

    /// None for what is no copy.
    fn original_of(&self, what: What) -> Option<What> {
        Some(match (what, *self.originals.get(&what.owner())?) {
            (What::Pin { unit, pin, .. }, Owner::Component(component)) => What::Pin { component, unit, pin },
            (What::Supply { pin, .. }, Owner::Supply(id)) => What::Supply { id, pin },
            (_, Owner::Wire(id)) => What::Wire(id),
            (_, Owner::Label(id)) => What::Label(id),
            _ => return None,
        })
    }
}
