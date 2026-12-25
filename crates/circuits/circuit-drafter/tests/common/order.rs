//! Whether components stand in order on their pages.

use allsmith_electronics_model::{Bounds, Point};

use super::Bench;

/// Of the pins, in nanometres.
pub const GRID: i64 = 1_270_000;
/// Between the edge of the page and what stands on it.
const MARGIN: i64 = 10 * GRID;

/// Whether the components stand where they should: on the grid with all of their pins, away from the edge of the page,
/// and with nothing else in between, not even in an empty corner.
pub fn assert_in_order(bench: &Bench, references: &[String], case: &str) {
    for reference in references {
        let component = bench.component(reference);
        let symbol = bench.project.catalog().symbol(component.symbol).unwrap();
        assert_eq!(component.units.len(), symbol.units.len(), "{case}: every unit of {reference} stands somewhere");
        for place in &component.units {
            let pins = symbol.units[usize::from(place.unit) - 1].pins.iter();
            for point in pins.map(|pin| place.frame().point(pin.at)).chain([place.at]) {
                assert_eq!(
                    (point.x % GRID, point.y % GRID),
                    (0, 0),
                    "{case}: {reference} is off the grid at {point:?}"
                );
            }
        }
    }
    for page in &bench.circuit().pages {
        let shown = bench.shown(page.id);
        let area = Bounds { min: Point::ORIGIN, max: Point::nm(page.size.width.nm(), page.size.height.nm()) };
        let area = area.grown(-MARGIN);
        for reference in references {
            let id = bench.component(reference).id.to_string();
            let Some(own) = shown.get(&id) else { continue };
            let bounds = Bounds::of(own.iter().copied()).unwrap();
            assert!(area.contains(bounds.min) && area.contains(bounds.max), "{case}: {reference} leaves the page");
            let others = shown.iter().filter(|(owner, _)| **owner != id);
            for (owner, points) in others {
                let point = points.iter().find(|point| bounds.contains(**point));
                assert_eq!(point, None, "{case}: {owner} is shown where {reference} stands");
            }
        }
    }
}

pub fn references(prefix: &str, count: usize) -> Vec<String> {
    (1..=count).map(|number| format!("{prefix}{number}")).collect()
}
