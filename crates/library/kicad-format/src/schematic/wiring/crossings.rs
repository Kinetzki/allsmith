//! Places where our netlister would connect more than KiCad does, or less.
//!
//! In KiCad a wire that ends on another one is connected with it only where a dot says so, and a dot also connects two
//! that merely cross. The mark of a net class does the same. For us the end alone decides (A116).

use std::collections::{BTreeMap, BTreeSet};

use allsmith_electronics_model::{Point, Wire, WireId};

use super::{
    draft::{Draft, DraftWire},
    spots::{End, Spots},
};
use crate::schematic::{losses::Losses, nets::Effort};

/// How often pieces of wires are joined to make room for others. After that, whatever is in the way is left out.
const ROUNDS: usize = 3;

/// What stands in the way of KiCad's nets.
#[derive(Default)]
struct InTheWay {
    wires: BTreeSet<usize>,
    labels: BTreeSet<usize>,
    /// Where two pieces of a run meet, by run. As one piece they connect with nothing there.
    seams: BTreeMap<usize, BTreeSet<Point>>,
}

/// Leaves the draft without places where wires of different nets connect. None when there is too much to compare.
pub(super) fn settle<'a>(draft: &mut Draft<'a>, effort: &mut Effort, losses: &mut Losses<'a>) -> Option<()> {
    for round in 0..=ROUNDS {
        let spots = Spots::new(draft, effort)?;
        let found = in_the_way(draft, &spots, round < ROUNDS, effort)?;
        if found.wires.is_empty() && found.labels.is_empty() && found.seams.is_empty() {
            return cut_at_dots(draft, &spots, effort);
        }
        remove(draft, &spots, found, losses);
    }
    let spots = Spots::new(draft, effort)?;
    cut_at_dots(draft, &spots, effort)
}

fn in_the_way(draft: &Draft<'_>, spots: &Spots, can_join: bool, effort: &mut Effort) -> Option<InTheWay> {
    let mut found = InTheWay::default();
    let net_of_run = |run: usize| spots.wires_of(run).next().map(|wire| draft.wires[wire].net);
    for spot in 0..spots.len() {
        let at = spots.at(spot);
        let Some(net) = spots.ends(spot).map(|end| draft.net(end)).next() else { continue };
        let foreign: Vec<usize> = spots.runs_at(spot).filter(|run| net_of_run(*run) != Some(net)).collect();
        if foreign.is_empty() {
            continue;
        }
        if spots.ends(spot).any(|end| matches!(end, End::Pin(_))) {
            for run in foreign {
                effort.spend(spots.wires_of(run).len())?;
                found.wires.extend(spots.wires_of(run).filter(|wire| holds(&draft.wires[*wire].wire, at)));
            }
            continue;
        }
        for end in spots.ends(spot) {
            match end {
                End::Label(label) => {
                    found.labels.insert(label);
                }
                End::Wire(wire) => match spots.runs.of_lines[wire] {
                    Some(run) if can_join && spots.runs.passes(run, at) => {
                        found.seams.entry(run).or_default().insert(at);
                    }
                    _ => {
                        found.wires.insert(wire);
                    }
                },
                End::Pin(_) => {}
            }
        }
    }
    Some(found)
}

/// Whether a place on the line of a wire is not beyond its ends.
fn holds(wire: &Wire, at: Point) -> bool {
    (wire.from.min(wire.to)..=wire.from.max(wire.to)).contains(&at)
}

fn remove<'a>(draft: &mut Draft<'a>, spots: &Spots, found: InTheWay, losses: &mut Losses<'a>) {
    let mut wires: Vec<Option<DraftWire>> = draft.wires.iter().copied().map(Some).collect();
    for wire in found.wires {
        let what = "wires that end or run on another one without being connected with it";
        losses.add(&draft.file.name, what, draft.wires[wire].origin);
        wires[wire] = None;
    }
    for (run, seams) in found.seams {
        join_pieces(&mut wires, spots.wires_of(run), &seams);
    }
    draft.wires = wires.into_iter().flatten().collect();
    let mut index = 0;
    draft.labels.retain(|label| {
        let is_lost = found.labels.contains(&index);
        if is_lost {
            losses.add(&draft.file.name, "names on the wire of another net", label.origin);
        }
        index += 1;
        !is_lost
    });
}

/// Makes one wire of all pieces of a run that meet at a seam.
fn join_pieces(wires: &mut [Option<DraftWire>], run: impl Iterator<Item = usize>, seams: &BTreeSet<Point>) {
    let ends = |wire: &Wire| (wire.from.min(wire.to), wire.from.max(wire.to));
    let mut pieces: Vec<_> = run.filter_map(|index| Some((ends(&wires[index]?.wire), index))).collect();
    pieces.sort_unstable();
    let mut last: Option<((Point, Point), usize)> = None;
    for ((from, to), index) in pieces {
        match &mut last {
            Some((known, first)) if from <= known.1 && (seams.contains(&from) || seams.contains(&known.1)) => {
                known.1 = known.1.max(to);
                wires[index] = None;
                if let Some(joined) = &mut wires[*first] {
                    (joined.wire.from, joined.wire.to) = *known;
                }
            }
            _ => last = Some(((from, to), index)),
        }
    }
}

/// Cuts a wire where a dot connects it with another one that only crosses it.
fn cut_at_dots(draft: &mut Draft<'_>, spots: &Spots, effort: &mut Effort) -> Option<()> {
    let dots = draft.file.junctions.iter().chain(&draft.file.class_marks).map(|at| *at + draft.shift);
    let dots: BTreeSet<Point> = dots.filter(|at| spots.find(*at).is_none()).collect();
    let dots: Vec<Point> = dots.into_iter().collect();
    let touches = spots.runs.touches(&dots, 0, effort)?;
    let mut cuts = Vec::new();
    for crossing in touches.chunk_by(|a, b| a.place == b.place).filter(|runs| runs.len() > 1) {
        let (run, at) = (crossing[0].run, dots[crossing[0].place]);
        effort.spend(spots.wires_of(run).len())?;
        cuts.extend(spots.wires_of(run).find(|wire| holds(&draft.wires[*wire].wire, at)).map(|wire| (wire, at)));
    }
    cuts.sort_unstable();
    for cuts in cuts.chunk_by(|a, b| a.0 == b.0) {
        let whole = draft.wires[cuts[0].0];
        let (from, to) = (whole.wire.from.min(whole.wire.to), whole.wire.from.max(whole.wire.to));
        let corners = cuts.iter().map(|(_, at)| *at).chain([to]);
        let mut start = from;
        for (piece, end) in corners.enumerate() {
            let wire = Wire { id: if piece == 0 { whole.wire.id } else { WireId::new() }, from: start, to: end };
            let wire = DraftWire { wire, ..whole };
            if piece == 0 {
                draft.wires[cuts[0].0] = wire;
            } else {
                draft.wires.push(wire);
            }
            start = end;
        }
    }
    Some(())
}
