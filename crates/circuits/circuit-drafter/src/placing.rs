//! Gives new components their places, in rows and in the order in which they were named.

use std::{collections::BTreeMap, sync::Arc};

use allsmith_electronics_model::{
    Bounds, Catalog, Circuit, ComponentId, Frame, Page, PageId, Point, SymbolId, Turn, UnitPlace,
};
use allsmith_electronics_state::Netlist;

use crate::{
    extent,
    sheet::{GRID, Sheet, Taken, moved},
};

/// Equal symbols stand in columns, unless a single long name would make these wider than this.
const WIDEST_COLUMN: i64 = 80 * GRID;

/// What a step says about how a new component is to stand, if not where.
#[derive(Clone, Copy)]
pub struct Wish {
    pub page: Option<PageId>,
    pub turn: Turn,
    pub mirrored: bool,
}

pub struct Places {
    /// To be added to the circuit.
    pub pages: Vec<Arc<Page>>,
    /// Each with the index of its component.
    pub units: Vec<(usize, UnitPlace)>,
}

/// Places for all units that have none yet, of the components that have a wish.
pub fn places(circuit: &Circuit, catalog: Catalog, nets: &Netlist, wishes: &BTreeMap<ComponentId, Wish>) -> Places {
    let waiting = waiting(circuit, catalog, nets, wishes);
    let cells = in_columns(&waiting);
    let sheets = circuit.pages.iter().map(|_| None).collect();
    let mut pages = Pages { circuit, catalog, nets, pages: circuit.pages.clone(), sheets };
    let places = waiting.iter().zip(1..).zip(&cells).map(|((waiting, next), cell)| {
        let Wish { page, turn, mirrored } = waiting.wish;
        let (page, place) = pages.take(page, *cell, &cells[next..]);
        // Its reference and value stand where its symbol has them.
        let (at, reference_text, value_text) = (place - waiting.offset, None, None);
        (waiting.component, UnitPlace { unit: waiting.number, page, at, turn, mirrored, reference_text, value_text })
    });
    let units = places.collect();
    Places { pages: pages.pages.split_off(circuit.pages.len()), units }
}

/// Has the first name that is free, and the size of the last page.
pub fn new_page(pages: &[Arc<Page>]) -> Page {
    let is_free = |name: &String| pages.iter().all(|page| page.name != *name);
    let name = (pages.len() + 1..).map(|number| format!("Page {number}")).find(is_free);
    let mut page = Page::new(PageId::new(), name.unwrap_or_default());
    if let Some(last) = pages.last() {
        page.size = last.size;
    }
    page
}

/// A unit that has no place yet.
struct Waiting {
    component: usize,
    symbol: SymbolId,
    number: u16,
    wish: Wish,
    /// By how much its pins miss the grid when its origin lies on it.
    offset: Point,
    /// How far it reaches around the point of the grid that it will get.
    cell: Bounds,
}

impl Waiting {
    fn column(&self) -> (SymbolId, u16, Turn, bool) {
        (self.symbol, self.number, self.wish.turn, self.wish.mirrored)
    }
}

fn waiting(circuit: &Circuit, catalog: Catalog, nets: &Netlist, wishes: &BTreeMap<ComponentId, Wish>) -> Vec<Waiting> {
    let mut waiting = Vec::new();
    for (index, component) in circuit.components.iter().enumerate() {
        let Some(wish) = wishes.get(&component.id) else { continue };
        let Ok(symbol) = catalog.symbol(component.symbol) else { continue };
        let frame = Frame::on_page(Point::ORIGIN, wish.turn, wish.mirrored);
        for (unit, number) in symbol.units.iter().zip(1..) {
            if component.units.iter().any(|place| place.unit == number) {
                continue;
            }
            let end = unit.pins.first().map_or(Point::ORIGIN, |pin| frame.point(pin.at));
            let offset = Point::nm(end.x.rem_euclid(GRID), end.y.rem_euclid(GRID));
            let cell = moved(extent::of_unit(component, Some(symbol), number, &frame, nets), -offset);
            waiting.push(Waiting { component: index, symbol: symbol.id, number, wish: *wish, offset, cell });
        }
    }
    waiting
}

/// The cells, with those of equal symbols made equally wide.
fn in_columns(waiting: &[Waiting]) -> Vec<Bounds> {
    let mut columns = BTreeMap::new();
    for unit in waiting {
        let column = columns.entry(unit.column()).or_insert(unit.cell);
        *column = column.and(unit.cell);
    }
    let in_column = |unit: &Waiting| {
        let column = columns.get(&unit.column()).filter(|column| column.width() <= WIDEST_COLUMN)?;
        let (min, max) = (Point::nm(column.min.x, unit.cell.min.y), Point::nm(column.max.x, unit.cell.max.y));
        Some(Bounds { min, max })
    };
    waiting.iter().map(|unit| in_column(unit).unwrap_or(unit.cell)).collect()
}

struct Pages<'a> {
    circuit: &'a Circuit,
    catalog: Catalog<'a>,
    nets: &'a Netlist,
    /// Those of the circuit, then the new ones.
    pages: Vec<Arc<Page>>,
    /// What stands on each of them, as far as somebody has asked.
    sheets: Vec<Option<Sheet>>,
}

impl Pages<'_> {
    /// On the page of the wish, otherwise on the first with room, otherwise on a new one.
    fn take(&mut self, wish: Option<PageId>, cell: Bounds, next: &[Bounds]) -> (PageId, Point) {
        let wished = wish.and_then(|wish| self.pages.iter().position(|page| page.id == wish));
        let mut candidates = wished.into_iter().chain(0..self.pages.len());
        let found = candidates.find_map(|index| Some((index, self.sheet(index).take(cell, next)?)));
        let (index, place) = found.unwrap_or_else(|| self.take_on_new_page(cell, next));
        (self.pages[index].id, place)
    }

    /// Something larger than a page rather gets the corner of one that is still blank.
    fn take_on_new_page(&mut self, cell: Bounds, next: &[Bounds]) -> (usize, Point) {
        let new = self.add_page();
        if let Some(place) = self.sheet(new).take(cell, next) {
            return (new, place);
        }
        let blank = (0..new).find(|index| self.sheet(*index).is_blank());
        if blank.is_some() {
            self.pages.pop();
            self.sheets.pop();
        }
        let index = blank.unwrap_or(new);
        (index, self.sheet(index).take_corner(cell))
    }

    fn add_page(&mut self) -> usize {
        self.pages.push(Arc::new(new_page(&self.pages)));
        self.sheets.push(None);
        self.pages.len() - 1
    }

    fn sheet(&mut self, index: usize) -> &mut Sheet {
        let page = &self.pages[index];
        let taken = || taken(page, self.circuit, self.catalog, self.nets);
        self.sheets[index].get_or_insert_with(|| Sheet::new(page.size, taken()))
    }
}

/// The room that everything on a page takes.
pub fn taken(page: &Page, circuit: &Circuit, catalog: Catalog, nets: &Netlist) -> Vec<Taken> {
    let symbol = |id: SymbolId| catalog.symbol(id).ok().map(Arc::as_ref);
    let units = circuit.components.iter().flat_map(|component| {
        let places = component.units.iter().filter(|place| place.page == page.id);
        places.map(|place| extent::of_unit(component, symbol(component.symbol), place.unit, &place.frame(), nets))
    });
    let supplies = page.supplies.iter().map(|supply| extent::of_supply(supply, symbol(supply.symbol)));
    let labels = page.labels.iter().map(|label| extent::of_label(label));
    let texts = page.texts.iter().filter_map(|text| extent::of_text(&text.place, &text.text, &Frame::HERE));
    let boxes = units.chain(supplies).chain(labels).chain(texts).map(Taken::Box);
    boxes.chain(page.wires.iter().map(|wire| Taken::Line(wire.from, wire.to))).collect()
}
