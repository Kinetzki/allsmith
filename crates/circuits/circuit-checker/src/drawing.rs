use allsmith_electronics_model::{Label, Point, Wire};

use crate::lines::Lines;

/// The index of a page in the circuit, and a place on it.
pub type Place = (usize, Point);

/// What ends at a place.
#[derive(Clone, Copy)]
pub enum End<'a> {
    /// Its index in the survey.
    Pin(usize),
    /// The net name that belongs to this pin and stands at the end of a short wire (D40).
    Name(usize),
    /// Its page and itself, as for wires.
    Label(usize, &'a Label),
    Wire(usize, &'a Wire),
}

/// What stands on the pages, as far as it connects.
pub struct Drawing<'a> {
    /// Sorted by place, then by kind, and then in the order of the document. At one place there are at most two of a
    /// kind.
    ends: Vec<(Place, End<'a>)>,
    lines: Lines<'a>,
}

/// It in the making.
#[derive(Default)]
pub struct Sketch<'a> {
    ends: Vec<(Place, End<'a>)>,
    wires: Vec<(Place, Point, End<'a>)>,
}

impl<'a> Sketch<'a> {
    pub fn add(&mut self, place: Place, end: End<'a>) {
        self.ends.push((place, end));
    }

    /// Its ends have to be added too.
    pub fn add_wire(&mut self, from: Place, to: Point, wire: End<'a>) {
        self.wires.push((from, to, wire));
    }

    /// Thousands of things can lie on each other. A second one of the same kind tells that there are others, and more
    /// would only have to be looked at again and again.
    pub fn finish<Kind: Ord>(mut self, kind: impl Fn(&End<'a>) -> Kind) -> Drawing<'a> {
        let compare = |(place, end): &(Place, End<'a>), (other_place, other): &(Place, End<'a>)| {
            place.cmp(other_place).then_with(|| kind(end).cmp(&kind(other)))
        };
        self.ends.sort_by(compare);
        let mut ends: Vec<(Place, End)> = Vec::with_capacity(self.ends.len());
        for end in self.ends {
            if ends.iter().nth_back(1).is_none_or(|other| compare(other, &end).is_ne()) {
                ends.push(end);
            }
        }
        let lines = Lines::new(self.wires, &ends);
        Drawing { ends, lines }
    }
}

impl<'a> Drawing<'a> {
    /// What ends here, but at most two of a kind.
    pub fn at(&self, place: Place) -> impl Iterator<Item = End<'a>> {
        let first = self.ends.partition_point(|(other, _)| *other < place);
        self.ends[first..].iter().take_while(move |(other, _)| *other == place).map(|(_, end)| *end)
    }

    /// The wires that pass over a place where something ends, without those that end there. Of several on one line,
    /// only one.
    pub fn over(&self, place: Place) -> impl Iterator<Item = End<'a>> {
        self.lines.over(place)
    }
}
