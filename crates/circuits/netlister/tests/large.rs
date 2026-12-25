//! The search for what lies on a wire, against one that looks at everything, and on a circuit of full size.

mod common;

use std::{collections::BTreeSet, sync::Arc};

use allsmith_electronics_model::{testing::Sample, *};

use common::*;

/// Numbers that look random and are the same in every run.
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, limit: i64) -> i64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) % limit as u64) as i64
    }

    /// In steps of the grid.
    fn at(&mut self) -> At {
        (self.below(13), self.below(9))
    }
}

fn on_grid((x, y): At) -> At {
    (x * 1_270, y * 1_270)
}

fn is_on((from, to): (At, At), at: At) -> bool {
    let (along, across) = ((to.0 - from.0, to.1 - from.1), (at.0 - from.0, at.1 - from.1));
    let is_between = |a: i64, b: i64, value: i64| (a.min(b)..=a.max(b)).contains(&value);
    along.0 * across.1 == along.1 * across.0 && is_between(from.0, to.0, at.0) && is_between(from.1, to.1, at.1)
}

/// The labels that belong together, each with its number.
fn pieces(wires: &[(At, At)], labels: &[At]) -> BTreeSet<BTreeSet<usize>> {
    let ends: Vec<At> = wires.iter().flat_map(|(from, to)| [*from, *to]).chain(labels.iter().copied()).collect();
    let mut piece: Vec<usize> = (0..ends.len()).collect();
    loop {
        let before = piece.clone();
        for wire in wires.iter().copied().chain(ends.iter().map(|end| (*end, *end))) {
            let on: Vec<usize> = (0..ends.len()).filter(|end| is_on(wire, ends[*end])).collect();
            let first = on.iter().map(|end| piece[*end]).min().unwrap();
            on.iter().for_each(|end| piece[*end] = first);
        }
        if piece == before {
            break;
        }
    }
    let of_labels = &piece[2 * wires.len()..];
    let together = |piece: &usize| (0..labels.len()).filter(|label| of_labels[*label] == *piece).collect();
    of_labels.iter().map(together).collect()
}

/// The ways to leave each end of a wire and each label, counted one by one.
fn expected_dots(wires: &[(At, At)], labels: &[At]) -> BTreeSet<Point> {
    let ends = wires.iter().flat_map(|(from, to)| [*from, *to]).chain(labels.iter().copied());
    let has_dot = |at: &At| {
        let on_it = wires.iter().filter(|wire| wire.0 != wire.1 && is_on(**wire, *at));
        let ways = on_it.flat_map(|(from, to)| [*from, *to]).filter(|end| end != at).map(|end| {
            let (x, y) = (end.0 - at.0, end.1 - at.1);
            let divisor =
                (1..=x.abs().max(y.abs())).rev().find(|divisor| x % divisor == 0 && y % divisor == 0).unwrap();
            (x / divisor, y / divisor)
        });
        ways.collect::<BTreeSet<_>>().len() > 2
    };
    ends.filter(has_dot).map(|at| point(on_grid(at))).collect()
}

#[test]
fn t_net_01_any_tangle_of_wires_is_connected_as_by_looking_at_everything() {
    let mut numbers = Numbers(7);
    for round in 0..300 {
        let wires: Vec<_> = (0..numbers.below(30)).map(|_| (numbers.at(), numbers.at())).collect();
        let labels: Vec<_> = (0..12).map(|_| numbers.at()).collect();
        let mut sample = Sample::new();
        draw(sample.page(), &wires.iter().map(|(from, to)| (on_grid(*from), on_grid(*to))).collect::<Vec<_>>());
        labels.iter().enumerate().for_each(|(index, at)| label(sample.page(), &index.to_string(), on_grid(*at)));

        let netlist = nets(&sample);
        let number = |name: &NetName| name.as_str().parse::<usize>().unwrap();
        let found = netlist.nets().iter().map(|net| {
            let others = netlist.meetings.iter().filter(|meeting| meeting.names[0] == net.name);
            others.map(|meeting| number(&meeting.names[1])).chain([number(&net.name)]).collect()
        });
        assert_eq!(found.collect::<BTreeSet<_>>(), pieces(&wires, &labels), "round {round}: {wires:?} {labels:?}");
        let dots = netlist.dots.values().flatten().copied().collect::<BTreeSet<_>>();
        assert_eq!(dots, expected_dots(&wires, &labels), "round {round}: {wires:?} {labels:?}");
    }
}

/// Resistors in rows. Each is connected with the next in its row over five pieces of wire, and the ends of the rows
/// lie on GND.
#[test]
fn t_net_01_a_circuit_of_full_size_is_connected_rightly() {
    const PAGES: usize = 5;
    const ROWS: usize = 20;
    const COLUMNS: usize = 50;
    let mut sample = Sample::new();
    let (resistor, gnd) = (sample.symbol("R").id, sample.symbol("GND").id);
    let template = sample.component("R", "R0");
    sample.circuit.pages = (0..PAGES).map(|page| Arc::new(Page::new(PageId::new(), format!("Page {page}")))).collect();
    let mut expected = vec![];
    let mut on_gnd = vec![];
    for index in 0..PAGES * ROWS * COLUMNS {
        let (row, column) = (index / COLUMNS % ROWS, index % COLUMNS);
        let page = &mut sample.circuit.pages[index / COLUMNS / ROWS];
        let (x, y) = (column as i64 * 12_700, row as i64 * 12_700);
        let place = UnitPlace { unit: 1, page: page.id, at: point((x, y)), ..template.units[0] };
        let reference = format!("R{index}");
        let component = Component { id: ComponentId::new(), reference, units: vec![place], ..template.clone() };
        assert_eq!(component.symbol, resistor);
        sample.circuit.components.push(Arc::new(component));
        let page = Arc::make_mut(page);
        let (top, bottom) = ((x, y + 3_810), (x, y - 3_810));
        if column == 0 {
            supply(page, gnd, "GND", top);
            on_gnd.push(format!("R{index}.1"));
        }
        if column + 1 == COLUMNS {
            supply(page, gnd, "GND", bottom);
            on_gnd.push(format!("R{index}.2"));
            continue;
        }
        let path = [
            bottom,
            (x, y - 5_080),
            (x + 5_080, y - 5_080),
            (x + 6_350, y),
            (x + 12_700, y + 5_080),
            (x + 12_700, y + 3_810),
        ];
        let pieces: Vec<_> = path.windows(2).map(|piece| (piece[0], piece[1])).collect();
        draw(page, &pieces);
        let names = [format!("Net-(R{index}-Pad2)"), format!("Net-(R{}-Pad1)", index + 1)];
        let pins = [format!("R{index}.2"), format!("R{}.1", index + 1)];
        let first = usize::from(names[1] < names[0]);
        expected.push(format!("{}: {} {}", names[first], pins[first], pins[1 - first]));
    }
    on_gnd.sort_by_key(|pin| pin.split_once('.').map(|(reference, _)| reference.to_owned()));
    expected.push(format!("GND: {}", on_gnd.join(" ")));
    expected.sort_by_key(|line| line.split_once(':').map(|(name, _)| name.to_owned()));

    let netlist = nets(&sample);
    assert_eq!(lines(&sample, &netlist), expected);
    assert_eq!(netlist.nets().iter().map(|net| net.wires.len()).sum::<usize>(), PAGES * ROWS * (COLUMNS - 1) * 5);
    assert!(netlist.meetings.is_empty() && netlist.dots.is_empty());
}
