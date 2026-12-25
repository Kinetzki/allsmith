use allsmith_electronics_model::Point;

use crate::{
    drawing::{Drawing, End, What},
    joined::Joined,
    names::Strength,
    pins::ComponentPin,
    places::Places,
    runs::runs,
};

/// From this many on, a dot shows that wires and pins at a place are connected.
const EXITS_WITH_DOT: usize = 3;

/// Which places are connected by wires.
pub struct Wiring<'d, 'a> {
    /// What ends at each place, sorted by place.
    pub ends: Vec<&'d [End<'a>]>,
    /// Of the places.
    pub joined: Joined,
    /// Sorted by place.
    pub dots: Vec<(usize, Point)>,
}

impl<'d, 'a> Wiring<'d, 'a> {
    pub fn new(drawing: &'d Drawing<'a>, pins: &[ComponentPin<'a>]) -> Self {
        let ends: Vec<_> = drawing.ends.chunk_by(|a, b| a.place == b.place).collect();
        let mut joined = Joined::new(ends.len());
        // Ways to leave each place: along a wire, or into a symbol.
        let mut exits: Vec<usize> = ends.iter().map(|ends| symbols_at(ends, pins)).collect();
        let mut first = 0;
        for (page, wires) in drawing.wires.iter().enumerate() {
            let after = first + ends[first..].partition_point(|ends| ends[0].place.0 == page);
            let places = Places::new((first..after).map(|index| (ends[index][0].place.1, index)).collect());
            for run in runs(wires) {
                let mut start = None;
                places.on(&run, &mut |point, index| {
                    joined.join(*start.get_or_insert(index), index);
                    exits[index] += if run.ends_at(point) { 1 } else { 2 };
                });
            }
            first = after;
        }
        let with_dot = ends.iter().zip(&exits).filter(|(_, exits)| **exits >= EXITS_WITH_DOT);
        let dots = with_dot.map(|(ends, _)| ends[0].place).collect();
        Self { ends, joined, dots }
    }
}

/// How many symbols have a pin here. Several pins of one symbol count once.
fn symbols_at(ends: &[End], pins: &[ComponentPin]) -> usize {
    let is_same = |a: &End, b: &End| match (a.what, b.what) {
        (What::Pin(a), What::Pin(b)) => pins[a].is_same_unit(&pins[b]),
        _ => false,
    };
    let symbols = ends.chunk_by(is_same);
    symbols
        .filter(|ends| matches!(ends[0].what, What::Pin(_) | What::Mark | What::Name(Strength::SupplySymbol, _)))
        .count()
}
