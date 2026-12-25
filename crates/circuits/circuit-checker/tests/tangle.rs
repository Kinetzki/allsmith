//! T-ERC-04: what hangs loose in a tangle of wires, against a way to find it that looks at everything.

mod common;

use allsmith_electronics_model::{PinKind::Passive, testing::Sample, *};
use allsmith_electronics_state::CircuitRule;

use common::*;

/// Numbers that look random and are the same in every run, and places in so many columns and rows.
struct Numbers(u64, [i64; 2]);

impl Numbers {
    fn below(&mut self, limit: i64) -> i64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) % limit as u64) as i64
    }

    fn at(&mut self) -> At {
        let [columns, rows] = self.1;
        (1_270 * self.below(columns), 1_270 * self.below(rows))
    }

    fn places(&mut self, most: i64) -> Vec<At> {
        (0..self.below(most + 1)).map(|_| self.at()).collect()
    }
}

#[derive(Debug)]
struct Tangle {
    wires: Vec<(At, At)>,
    /// Each has a name of its own.
    labels: Vec<At>,
    /// Of one component.
    pins: Vec<At>,
}

/// Its rule, its items and its place.
type Mistake = (&'static str, Vec<String>, At);

fn along((from, to): (At, At)) -> At {
    (to.0 - from.0, to.1 - from.1)
}

fn is_parallel(a: At, b: At) -> bool {
    a.0 * b.1 == a.1 * b.0
}

fn is_on((from, to): (At, At), at: At) -> bool {
    let is_between = |a: i64, b: i64, value: i64| (a.min(b)..=a.max(b)).contains(&value);
    let is_near = is_between(from.0, to.0, at.0) && is_between(from.1, to.1, at.1);
    is_near && is_parallel(along((from, to)), along((from, at)))
}

fn standing_at(at: At, places: &[At]) -> impl Iterator<Item = usize> {
    (0..places.len()).filter(move |index| places[*index] == at)
}

impl Tangle {
    fn random(numbers: &mut Numbers) -> Self {
        let wires = numbers.places(24).into_iter().map(|from| (from, numbers.at())).collect();
        Self { wires, labels: numbers.places(6), pins: numbers.places(4) }
    }

    fn sample(&self) -> Sample {
        let names: Vec<_> = (1..=self.pins.len()).map(|number| (number.to_string(), format!("P{number}"))).collect();
        let pins: Vec<PinOf> = names.iter().map(|(number, name)| (number.as_str(), name.as_str(), Passive)).collect();
        let mut sample = parts(&[("U1", &pins)]);
        change_symbol(&mut sample, "U1", |symbol| {
            symbol.units[0].pins.iter_mut().zip(&self.pins).for_each(|(pin, at)| pin.at = point(*at));
        });
        component(&mut sample, "U1").units[0].at = Point::ORIGIN;
        draw(&mut sample, &self.wires);
        self.labels.iter().enumerate().for_each(|(index, at)| label(&mut sample, &format!("L{index}"), *at));
        sample
    }

    fn wires_at(&self, at: At) -> Vec<usize> {
        (0..self.wires.len()).filter(|wire| is_on(self.wires[*wire], at)).collect()
    }

    /// The wires, labels and pins that are connected with each other. Whatever ends at a place connects all that is
    /// there.
    fn pieces(&self) -> Vec<[Vec<usize>; 3]> {
        let ends = self.wires.iter().flat_map(|(from, to)| [*from, *to]);
        let places: Vec<At> = ends.chain(self.labels.iter().copied()).chain(self.pins.iter().copied()).collect();
        let starts = [0, self.wires.len(), self.wires.len() + self.labels.len()];
        let mut piece_of: Vec<usize> = (0..starts[2] + self.pins.len()).collect();
        loop {
            let before = piece_of.clone();
            for at in &places {
                let labels = standing_at(*at, &self.labels).map(|label| starts[1] + label);
                let pins = standing_at(*at, &self.pins).map(|pin| starts[2] + pin);
                let together: Vec<usize> = self.wires_at(*at).into_iter().chain(labels).chain(pins).collect();
                let first = together.iter().map(|thing| piece_of[*thing]).min().unwrap();
                together.iter().for_each(|thing| piece_of[*thing] = first);
            }
            if piece_of == before {
                break;
            }
        }
        let of_kind = |piece: usize, first: usize, after: usize| {
            (first..after).filter(|thing| piece_of[*thing] == piece).map(|thing| thing - first).collect()
        };
        let piece = |piece| {
            let [wires, labels, pins] = starts;
            [of_kind(piece, wires, labels), of_kind(piece, labels, pins), of_kind(piece, pins, piece_of.len())]
        };
        (0..piece_of.len()).map(piece).collect()
    }

    fn mistakes(&self) -> Vec<Mistake> {
        let mut mistakes = Vec::new();
        for [wires, labels, pins] in self.pieces() {
            let name = |label: usize| format!("L{label}");
            let of_label = |label: &usize| ("label_dangling", vec![name(*label)], self.labels[*label]);
            match (labels.as_slice(), pins.as_slice()) {
                ([], []) if !wires.is_empty() => {
                    let items = wires.iter().map(|wire| format!("wire {wire}")).collect();
                    mistakes.push(("wire_dangling", items, self.wires[wires[0]].0));
                    continue;
                }
                ([], [pin]) => {
                    mistakes.push(("pin_not_connected", vec![format!("U1.{}", pin + 1)], self.pins[*pin]));
                }
                ([label, ..], [pin]) => {
                    let items = vec![name(*label), format!("U1.{}", pin + 1)];
                    mistakes.push(("isolated_pin_label", items, self.labels[*label]));
                }
                // With wires the first one stands for all, because they name the same net.
                (labels, []) => mistakes.extend(labels.iter().map(of_label).take(match wires.len() {
                    0 => labels.len(),
                    _ => 1,
                })),
                _ => {}
            }
            for wire in wires {
                let is_loose =
                    |at: &At| self.wires_at(*at) == [wire] && !self.labels.contains(at) && !self.pins.contains(at);
                let ends: [At; 2] = self.wires[wire].into();
                if let Some(at) = ends.into_iter().find(is_loose) {
                    mistakes.push(("unconnected_wire_endpoint", vec![format!("wire {wire}")], at));
                }
            }
        }
        for (index, at) in self.labels.iter().enumerate() {
            let lines = self.lines_over(*at);
            if lines > 1 {
                mistakes.push(("label_multiple_wires", vec![format!("L{index}"), format!("{lines} wires")], *at));
            }
        }
        mistakes.sort();
        mistakes
    }

    /// On how many straight lines wires pass over a place without ending there.
    fn lines_over(&self, at: At) -> usize {
        let wires = self.wires.iter().filter(|wire| is_on(**wire, at) && wire.0 != at && wire.1 != at);
        let ways: Vec<At> = wires.map(|wire| along(*wire)).collect();
        (0..ways.len()).filter(|index| !ways[..*index].iter().any(|way| is_parallel(*way, ways[*index]))).count()
    }
}

fn found(sample: &Sample) -> Vec<Mistake> {
    let problems = check(sample).into_iter().filter(|problem| problem.rule != CircuitRule::MultipleNetNames);
    let mistakes = problems.map(|problem| {
        let mut items: Vec<_> = problem.items.iter().map(|item| called(sample, item)).collect();
        if problem.rule == CircuitRule::LabelMultipleWires {
            let lines = items.split_off(1).len();
            items.push(format!("{lines} wires"));
        }
        (problem.rule.key(), items, (problem.at.x / 1000, problem.at.y / 1000))
    });
    let mut mistakes: Vec<_> = mistakes.collect();
    mistakes.sort();
    mistakes
}

#[test]
fn t_erc_04_any_tangle_of_wires_is_judged_as_by_looking_at_everything() {
    for size in [[13, 9], [4, 3]] {
        let mut numbers = Numbers(5, size);
        for round in 0..500 {
            let tangle = Tangle::random(&mut numbers);
            assert_eq!(found(&tangle.sample()), tangle.mistakes(), "round {round}: {tangle:?}");
        }
    }
}
