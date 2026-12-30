//! Finds what touches something on a page without looking through the whole page.

use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

use allsmith_electronics_model::{
    Bounds, Catalog, Circuit, CircuitEdit, Component, Page, PageId, Point, apply::CircuitEditor,
};

use crate::{
    sheet::GRID,
    touch::{self, Line, Owner, Thing},
};

/// Along each edge of a page.
const MOST_SQUARES: i64 = 128;
/// So that a page that is still empty can fill up.
const FEWEST_THINGS: usize = 1_000;

/// Everything on a page that can touch something else.
pub struct Field {
    /// Those that were taken away stay in the list, but nothing leads to them any more.
    things: Vec<Thing>,
    by_owner: HashMap<Owner, Vec<usize>>,
    table: Table,
    /// What lies in each square of the table.
    squares: Vec<Vec<usize>>,
}

impl Field {
    pub fn new(circuit: &Circuit, catalog: Catalog, page: &Page) -> Self {
        let things: Vec<Thing> = touch::on_page(circuit, catalog, page).collect();
        let table = Table::over(&things);
        let squares = vec![Vec::new(); (table.columns * table.rows) as usize];
        let by_owner = HashMap::with_capacity(things.len());
        let mut field = Self { things: Vec::with_capacity(things.len()), by_owner, table, squares };
        for thing in things {
            field.add(thing);
        }
        field
    }

    /// The places of all things that were ever added.
    pub fn all(&self) -> std::ops::Range<usize> {
        0..self.things.len()
    }

    pub fn thing(&self, index: usize) -> &Thing {
        &self.things[index]
    }

    pub fn of(&self, owner: Owner) -> &[usize] {
        self.by_owner.get(&owner).map_or(&[], Vec::as_slice)
    }

    pub fn add(&mut self, thing: Thing) -> usize {
        let index = self.things.len();
        for square in self.table.crossed(&thing.line) {
            self.squares[square].push(index);
        }
        self.by_owner.entry(thing.what.owner()).or_default().push(index);
        self.things.push(thing);
        index
    }

    pub fn take(&mut self, index: usize) {
        let thing = &self.things[index];
        for square in self.table.crossed(&thing.line) {
            self.squares[square].retain(|other| *other != index);
        }
        if let Some(own) = self.by_owner.get_mut(&thing.what.owner()) {
            own.retain(|other| *other != index);
        }
    }

    pub fn take_all(&mut self, owner: Owner) {
        for index in self.of(owner).to_vec() {
            self.take(index);
        }
    }

    /// In the order in which they were added.
    pub fn touching(&self, line: &Line) -> Vec<usize> {
        let near = self.table.crossed(line).flat_map(|square| &self.squares[square]).copied();
        let mut found: Vec<usize> = near.filter(|index| self.things[*index].line.touches(line)).collect();
        found.sort_unstable();
        found.dedup();
        found
    }
}

/// Divides a page into squares. What lies further out belongs to those at its edge.
#[derive(Clone, Copy)]
struct Table {
    corner: Point,
    /// The side of a square.
    side: i64,
    columns: i64,
    rows: i64,
}

impl Table {
    /// With about one square for each thing.
    fn over(things: &[Thing]) -> Self {
        let ends = things.iter().flat_map(|thing| [thing.line.from, thing.line.to]);
        let bounds = Bounds::of(ends).unwrap_or(Bounds { min: Point::ORIGIN, max: Point::ORIGIN });
        let (width, height) = (bounds.width() + 1, bounds.height() + 1);
        let side = (width as f64 * height as f64 / things.len().max(FEWEST_THINGS) as f64).sqrt() as i64;
        let side = side.max(width.max(height) / MOST_SQUARES + 1).max(GRID);
        Self { corner: bounds.min, side, columns: width / side + 1, rows: height / side + 1 }
    }

    fn column(self, x: i64) -> i64 {
        (x - self.corner.x).div_euclid(self.side).clamp(0, self.columns - 1)
    }

    fn row(self, y: i64) -> i64 {
        (y - self.corner.y).div_euclid(self.side).clamp(0, self.rows - 1)
    }

    /// All squares that a line runs through, and perhaps some beside it.
    fn crossed(self, line: &Line) -> impl Iterator<Item = usize> + use<> {
        let (low, high) = if line.from.y <= line.to.y { (line.from, line.to) } else { (line.to, line.from) };
        let (first, last) = (self.row(low.y), self.row(high.y));
        let x_at = move |y: i64| {
            let along = i128::from(high.x - low.x) * i128::from(y - low.y);
            low.x + (along / i128::from(high.y - low.y)) as i64
        };
        (first..=last).flat_map(move |row| {
            let enters = if row == first { low.x } else { x_at(self.corner.y + row * self.side) };
            let leaves = if row == last { high.x } else { x_at(self.corner.y + (row + 1) * self.side) };
            // The division may have cut off less than a nanometre.
            let (left, right) = (self.column(enters.min(leaves) - 1), self.column(enters.max(leaves) + 1));
            (left..=right).map(move |column| (row * self.columns + column) as usize)
        })
    }
}

/// The fields of the pages that something was asked about.
#[derive(Default)]
pub struct Fields(BTreeMap<PageId, Field>);

impl Fields {
    pub fn on(&mut self, page: &Page, circuit: &Circuit, catalog: Catalog) -> &mut Field {
        self.0.entry(page.id).or_insert_with(|| Field::new(circuit, catalog, page))
    }

    /// Brings them up to date after an edit. `editor` holds what it has led to.
    pub fn follow(&mut self, edit: &CircuitEdit, editor: &CircuitEditor, catalog: Catalog) {
        match edit {
            CircuitEdit::AddComponent { component: Component { id, .. } }
            | CircuitEdit::SetUnits { component: id, .. }
            | CircuitEdit::SetPins { component: id, .. } => {
                for (page, field) in &mut self.0 {
                    field.take_all(Owner::Component(*id));
                    let component = editor.component(*id).map(Arc::as_ref);
                    for thing in component.into_iter().flat_map(|it| touch::of_component(it, catalog, *page)) {
                        field.add(thing);
                    }
                }
            }
            CircuitEdit::Draw { page, wires, labels, supplies, texts: _ } => {
                let wired = wires.iter().map(|wire| (Owner::Wire(wire.id), vec![touch::of_wire(wire)]));
                let named = labels.iter().map(|label| (Owner::Label(label.id), vec![touch::of_label(label)]));
                let supplied = supplies.iter();
                let supplied = supplied.map(|it| (Owner::Supply(it.id), touch::of_supply(it, catalog).collect()));
                for (owner, things) in wired.chain(named).chain(supplied) {
                    self.take(owner);
                    if let Some(field) = self.0.get_mut(page) {
                        things.into_iter().for_each(|thing| {
                            field.add(thing);
                        });
                    }
                }
            }
            CircuitEdit::Delete { components, wires, labels, supplies, texts: _ } => {
                components.iter().for_each(|id| self.take(Owner::Component(*id)));
                wires.iter().for_each(|id| self.take(Owner::Wire(*id)));
                labels.iter().for_each(|id| self.take(Owner::Label(*id)));
                supplies.iter().for_each(|id| self.take(Owner::Supply(*id)));
            }
            CircuitEdit::DeletePage { page } => {
                self.0.remove(page);
            }
            CircuitEdit::RenameNet { .. } => self.0.clear(),
            CircuitEdit::AddPage { .. }
            | CircuitEdit::SetPage { .. }
            | CircuitEdit::SetDetails { .. }
            | CircuitEdit::SetSimulation { .. }
            | CircuitEdit::SetTestSetup { .. }
            | CircuitEdit::DeleteTestSetup { .. }
            | CircuitEdit::AcceptProblem { .. }
            | CircuitEdit::TakeBackAccepted { .. } => {}
        }
    }

    fn take(&mut self, owner: Owner) {
        for field in self.0.values_mut() {
            field.take_all(owner);
        }
    }
}
