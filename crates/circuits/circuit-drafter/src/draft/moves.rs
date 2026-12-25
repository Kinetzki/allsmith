//! Moves things on pages, and units from one page to another.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use allsmith_doc_model::DocError;
use allsmith_electronics_model::{
    CircuitEdit, Component, ComponentId, Label, PageId, PageText, Point, Turn, UnitPlace, Wire, WireId,
};

use super::{Draft, items, picked::Picked};
use crate::{
    ItemName, Parts,
    error::{invalid, renamed},
    field::Field,
    moving::{self, Blocked, Moved, Shift},
    pins::unit_of,
    touch::{Line, Owner, What},
};

/// Where a unit is to stand. What is left out stays as it is.
pub(super) struct Place {
    pub page: Option<PageId>,
    pub at: Option<Point>,
    pub turn: Option<Turn>,
    pub mirrored: Option<bool>,
}

pub(super) fn shift(
    path: &str,
    by: Point,
    turn: Turn,
    mirrored: bool,
    around: Option<Point>,
) -> Result<Shift, DocError> {
    let is_plain = turn == Turn::None && !mirrored;
    let around = around.or(is_plain.then_some(Point::ORIGIN));
    let around = around.ok_or_else(|| invalid(format!("{path}.around"), "is needed for turning and mirroring"))?;
    Ok(Shift::new(around, by, turn, mirrored))
}

impl<P: Parts> Draft<'_, P> {
    pub(super) fn move_items(&mut self, path: &str, names: &[ItemName], shift: Shift) -> Result<(), DocError> {
        let mut picked = self.picked(path, names)?;
        for (path, ItemName(name)) in items(format!("{path}.items"), names)? {
            if name.contains(':') {
                continue;
            }
            let component = self.component(name)?;
            if component.units.is_empty() {
                return Err(invalid(path, format!("{} stands on no page yet", component.reference)));
            }
            picked.units.extend(component.units.iter().map(|place| (component.id, place.unit)));
        }
        let captions = picked.take_captions();
        let pages = self.by_page(picked)?;
        if shift.is_nothing() {
            return Ok(());
        }
        for (page, picked) in pages {
            self.carry(path, "by", &picked, &shift, [page, page])?;
        }
        self.move_captions(captions, &shift).map_err(|error| renamed(error, |_| format!("{path}.by")))
    }

    pub(super) fn place(&mut self, path: &str, name: &str, unit: u16, to: Place) -> Result<(), DocError> {
        let component = Arc::clone(self.component(name)?);
        if let Some(page) = to.page {
            self.page(path, page)?;
        }
        let Some(old) = component.units.iter().find(|place| place.unit == unit) else {
            return self.place_first(path, &component, unit, to);
        };
        let new = UnitPlace {
            page: to.page.unwrap_or(old.page),
            at: to.at.unwrap_or(old.at),
            turn: to.turn.unwrap_or(old.turn),
            mirrored: to.mirrored.unwrap_or(old.mirrored),
            ..*old
        };
        if new == *old {
            return Ok(());
        }
        let unit = Picked { units: BTreeSet::from([(component.id, unit)]), ..Picked::default() };
        self.carry(path, "at", &unit, &Shift::between(old, &new), [old.page, new.page])
    }

    /// Puts a unit on a page that has stood on none. It connects whatever it touches there, as if it were drawn.
    fn place_first(&mut self, path: &str, component: &Component, unit: u16, to: Place) -> Result<(), DocError> {
        let symbol = self.copies.catalog().symbol(component.symbol)?;
        if unit_of(symbol, unit).is_none() {
            return Err(invalid(format!("{path}.unit"), format!("the symbol has no unit {unit}")));
        }
        let Some(at) = to.at else {
            let reason = format!("is needed, because unit {unit} of {} stands on no page yet", component.reference);
            return Err(invalid(format!("{path}.at"), reason));
        };
        let beside = component.units.first().map(|place| place.page);
        let first = self.editor.circuit().pages.first().map(|page| page.id);
        let Some(page) = to.page.or(beside).or(first) else { return Ok(()) };
        let (turn, mirrored) = (to.turn.unwrap_or_default(), to.mirrored.unwrap_or_default());
        let new = UnitPlace { unit, page, at, turn, mirrored, reference_text: None, value_text: None };
        let units = component.units.iter().copied().chain([new]).collect();
        let edit = CircuitEdit::SetUnits { component: component.id, units };
        self.edit(edit).map_err(|error| renamed(error, |_| format!("{path}.at")))
    }

    /// What stands on each page. Fails if something stands on none.
    fn by_page(&self, mut picked: Picked) -> Result<Vec<(PageId, Picked)>, DocError> {
        let mut units: BTreeMap<PageId, BTreeSet<(ComponentId, u16)>> = BTreeMap::new();
        for (id, unit) in std::mem::take(&mut picked.units) {
            let places = self.editor.component(id).into_iter().flat_map(|component| &component.units);
            for place in places.filter(|place| place.unit == unit) {
                units.entry(place.page).or_default().insert((id, unit));
            }
        }
        let pages = self.editor.circuit().pages.iter().map(|page| {
            let here = Picked {
                units: units.remove(&page.id).unwrap_or_default(),
                wires: taken(&mut picked.wires, page.wires.iter().map(|wire| wire.id)),
                labels: taken(&mut picked.labels, page.labels.iter().map(|label| label.id)),
                supplies: taken(&mut picked.supplies, page.supplies.iter().map(|supply| supply.id)),
                texts: taken(&mut picked.texts, page.texts.iter().map(|text| text.id)),
                ..Picked::default()
            };
            (page.id, here)
        });
        let pages: Vec<_> = pages.collect();
        let missing = picked.wires.first().map(|id| ("wire", id.to_string()));
        let missing = missing.or_else(|| Some(("net name", picked.labels.first()?.to_string())));
        let missing = missing.or_else(|| Some(("supply symbol", picked.supplies.first()?.to_string())));
        let missing = missing.or_else(|| Some(("text", picked.texts.first()?.to_string())));
        match missing {
            Some((what, id)) => Err(DocError::NotFound { what, id }),
            None => Ok(pages),
        }
    }

    /// `place` is the field of the step that says where things go.
    fn carry(
        &mut self,
        path: &str,
        place: &str,
        picked: &Picked,
        shift: &Shift,
        [from, to]: [PageId; 2],
    ) -> Result<(), DocError> {
        let place = format!("{path}.{place}");
        let Some(field) = self.field(from) else { return Ok(()) };
        let things = things(field, picked);
        let mut lifted = moving::lift(field, &things, shift);
        if from != to {
            if let Some((thing, other)) = lifted.bond() {
                let reason = format!("{} {}", self.called(thing), self.held_by(other));
                return Err(invalid(format!("{path}.page"), reason));
            }
            lifted = lifted.onto_other_page();
        }
        let Some(field) = self.field(to) else { return Ok(()) };
        let moved = lifted.put_down(field).map_err(|blocked| invalid(&place, self.reason(blocked)))?;
        self.put_units(picked, shift, to).map_err(|error| renamed(error, |_| place.clone()))?;
        self.put_marks(picked, &moved, shift, [from, to]).map_err(|error| renamed(error, |_| place.clone()))?;
        for (what, length) in moved.names {
            self.set_length(&place, what, length)?;
        }
        Ok(())
    }

    fn put_units(&mut self, picked: &Picked, shift: &Shift, page: PageId) -> Result<(), DocError> {
        let components: BTreeSet<ComponentId> = picked.units.iter().map(|(component, _)| *component).collect();
        for id in components {
            let Some(component) = self.editor.component(id) else { continue };
            let units = component.units.iter().map(|place| {
                if picked.units.contains(&(id, place.unit)) { UnitPlace { page, ..shift.unit(place) } } else { *place }
            });
            let units = units.collect();
            self.edit(CircuitEdit::SetUnits { component: id, units })?;
        }
        Ok(())
    }

    fn put_marks(
        &mut self,
        picked: &Picked,
        moved: &Moved,
        shift: &Shift,
        [from, to]: [PageId; 2],
    ) -> Result<(), DocError> {
        let Some(page) = self.editor.circuit().page(from) else { return Ok(()) };
        let wires = moved.wires.iter();
        let wires = wires.filter_map(|(id, line)| line.map(|Line { from, to }| Wire { id: *id, from, to }));
        let gone = moved.wires.iter().filter(|(_, line)| line.is_none()).map(|(id, _)| *id);
        let labels = page.labels.iter().filter_map(|label| {
            let new = Label { at: *moved.labels.get(&label.id)?, ..shift.label(label) };
            (new != **label || from != to).then_some(new)
        });
        let supplies = page.supplies.iter().filter(|supply| picked.supplies.contains(&supply.id));
        let texts = page.texts.iter().filter(|text| picked.texts.contains(&text.id));
        let (wires, labels): (Vec<Wire>, Vec<Label>) = (wires.collect(), labels.collect());
        let supplies: Vec<_> = supplies.map(|supply| shift.supply(supply)).collect();
        let texts = texts.map(|text| PageText { place: shift.text(text.place), ..PageText::clone(text) });
        let texts: Vec<PageText> = texts.collect();
        let gone: Vec<WireId> = gone.collect();
        if !(wires.is_empty() && labels.is_empty() && supplies.is_empty() && texts.is_empty()) {
            self.edit(CircuitEdit::Draw { page: to, wires, labels, supplies, texts })?;
        }
        if !gone.is_empty() {
            let (components, labels, supplies, texts) = (vec![], vec![], vec![], vec![]);
            self.edit(CircuitEdit::Delete { components, wires: gone, labels, supplies, texts })?;
        }
        Ok(())
    }

    fn reason(&self, blocked: Blocked) -> String {
        match blocked {
            Blocked::Touch { what, other, at } => {
                let (what, other) = (self.called(what), self.called(other));
                format!("{what} would touch {other} at {at:?}, which would connect them")
            }
            Blocked::Name(what) => format!("there is no room for a name at {}", self.called(what)),
            Blocked::Wire(what) => format!("there is no room for the wire of {}", self.called(what)),
        }
    }
}

/// Those that stand on the page of the field, by their places in it.
fn things(field: &Field, picked: &Picked) -> BTreeSet<usize> {
    let wires = picked.wires.iter().map(|id| Owner::Wire(*id));
    let labels = picked.labels.iter().map(|id| Owner::Label(*id));
    let supplies = picked.supplies.iter().map(|id| Owner::Supply(*id));
    let drawn = wires.chain(labels).chain(supplies).flat_map(|owner| field.of(owner));
    let pins = picked.units.iter().flat_map(|(component, number)| {
        let pins = field.of(Owner::Component(*component)).iter();
        pins.filter(move |index| matches!(field.thing(**index).what, What::Pin { unit, .. } if unit == *number))
    });
    drawn.chain(pins).copied().collect()
}

/// Takes those out of `wanted` that are among `ids`.
fn taken<I: Ord>(wanted: &mut BTreeSet<I>, ids: impl Iterator<Item = I>) -> BTreeSet<I> {
    ids.filter(|id| wanted.remove(id)).collect()
}
