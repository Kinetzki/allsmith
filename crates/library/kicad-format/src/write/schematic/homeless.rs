//! Places for units that stand on no page. KiCad knows only what stands somewhere.

use std::sync::Arc;

use allsmith_electronics_model::{Bounds, Component, Frame, Page, PageId, PinUse, Point, SymbolUnit, Turn, UnitPlace};

use crate::schematic::GRID;

/// Room for texts around a unit.
const ROOM: i64 = 4 * GRID;

/// They stand in rows below the first page, from left to right.
pub(super) struct Homeless {
    page: Option<PageId>,
    width: i64,
    next: Point,
    /// How far the row reaches down so far.
    bottom: i64,
}

impl Homeless {
    pub fn beside(page: Option<&Arc<Page>>) -> Self {
        let width = page.map_or(0, |page| page.size.width.nm());
        Self { page: page.map(|page| page.id), width, next: Point::nm(0, -ROOM), bottom: -ROOM }
    }

    /// None when there is no page at all.
    pub fn place(&mut self, component: &Component, unit: &SymbolUnit, number: u16) -> Option<UnitPlace> {
        let page = self.page?;
        let bounds = bounds(component, unit);
        if self.next.x > 0 && self.next.x + bounds.width() + GRID > self.width {
            self.next = Point::nm(0, self.bottom);
        }
        let up = |nm: i64| nm.div_euclid(GRID) * GRID + GRID;
        let at = Point::nm(up(self.next.x - bounds.min.x), -up(bounds.max.y - self.next.y));
        self.next.x = at.x + bounds.max.x;
        self.bottom = self.bottom.min(at.y + bounds.min.y);
        let place = UnitPlace {
            unit: number,
            page,
            at,
            turn: Turn::None,
            mirrored: false,
            reference_text: None,
            value_text: None,
        };
        Some(place)
    }
}

/// What the unit takes up with the wires at its pins, as seen from its symbol.
fn bounds(component: &Component, unit: &SymbolUnit) -> Bounds {
    let ends = unit.pins.iter().flat_map(|pin| {
        let length = match component.pins.get(&pin.number) {
            Some(PinUse::Net { length, .. }) => *length,
            _ => pin.length,
        };
        [pin.at, Frame::new(pin.at, (pin.turn + Turn::Half).into()).point(Point::nm(length.nm(), 0))]
    });
    let corners = unit.drawings.iter().flat_map(|drawing| drawing.shape.path());
    let nothing = Bounds { min: Point::ORIGIN, max: Point::ORIGIN };
    ends.chain(corners).map(|at| Bounds { min: at, max: at }).fold(nothing, Bounds::and).grown(ROOM)
}

#[cfg(test)]
mod tests {
    use allsmith_electronics_model::testing::Sample;

    use super::*;

    #[test]
    fn t_kicad_05_units_without_a_page_do_not_lie_over_each_other() {
        let page = Arc::new(Page::new(PageId::new(), "Page"));
        let sample = Sample::new().with("R", &["R1"]);
        let component = &*sample.circuit.components[0];
        let symbol = sample.symbols.iter().find(|symbol| symbol.id == component.symbol).unwrap();
        let mut homeless = Homeless::beside(Some(&page));
        let places: Vec<_> = (0..100).map(|_| homeless.place(component, &symbol.units[0], 1).unwrap()).collect();
        let around = |place: &UnitPlace| {
            let bounds = bounds(component, &symbol.units[0]);
            Bounds { min: place.at + bounds.min, max: place.at + bounds.max }
        };
        for (index, place) in places.iter().enumerate() {
            assert!(around(place).max.y < 0 && around(place).max.x <= page.size.width.nm());
            assert!(places[..index].iter().all(|other| !around(other).overlaps(&around(place))));
            assert_eq!((place.at.x % GRID, place.at.y % GRID), (0, 0));
        }
        assert!(places.last().unwrap().at.y < places[0].at.y, "several rows");
    }
}
