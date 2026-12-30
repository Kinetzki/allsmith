//! T-DRC-07: the check of a board finds on KiCad's demo boards what KiCad finds on them.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

use allsmith_board_checker::check;
use allsmith_copper_geometry::Copper;
use allsmith_electronics_model::{NetName, Point};
use allsmith_electronics_state::{BoardItem, BoardRule, BoardState};
use serde::Deserialize;

use super::{compare::net_of_ours, kicad::Demos, ours, python::ask};

/// With 2 and with 4 copper layers. Neither has curved tracks, of which we keep the pieces, or teardrops.
const BOARDS: [&str; 2] = ["multichannel_mixer", "kit-dev-coldfire-xilinx_5213"];
/// Works in KiCad's own Python.
const SCRIPT: &str = include_str!("checks.py");
/// In millimetres. Less is not a mistake (A126), and KiCad writes four decimals.
const TOLERANCE: f64 = 0.0011;
/// KiCad has nothing like these.
const OURS_ALONE: [BoardRule; 7] = [
    BoardRule::NotPlaced,
    BoardRule::OutsideBoard,
    BoardRule::AreaNotFilled,
    BoardRule::TrackCurrent,
    BoardRule::ViaCurrent,
    BoardRule::GroundCut,
    BoardRule::BrokenLink,
];
/// Here all holes of a component under another one are one problem, so they are compared by component.
const OF_HOLES: [BoardRule; 2] = [BoardRule::PthInsideCourtyard, BoardRule::NpthInsideCourtyard];

#[derive(Deserialize)]
struct Checked {
    board: PathBuf,
    /// Where the first footprint lies on KiCad's sheet.
    first: [i64; 2],
    problems: Vec<Problem>,
    /// How many connections of each net are open.
    open: BTreeMap<String, usize>,
}

#[derive(Deserialize)]
struct Problem {
    rule: String,
    items: BTreeSet<String>,
    /// In millimetres.
    measured: Option<f64>,
}

/// What was measured, by the rule and what breaks it. The least of it, if there is more than one place.
type Problems = BTreeMap<(String, BTreeSet<String>), Option<f64>>;

#[test]
#[ignore = "needs KiCad 10"]
fn t_drc_07_the_check_finds_what_kicad_finds() {
    let demos = Demos::copied();
    let mut report = String::new();
    let mut number = 0;
    let (checked, _): (Vec<Checked>, _) = ask(SCRIPT, &demos.named(&BOARDS));
    for kicad in checked {
        let state = ours::settled(ours::read(&kicad.board).item);
        let (ours, ours_open) = of_allsmith(&state, kicad.first);
        let theirs = of_kicad(kicad.problems, &ours);
        let open = kicad.open.iter().map(|(net, count)| (net_of_ours(net), *count)).collect();
        number += theirs.len();
        for line in differences(&theirs, &ours).into_iter().chain(open_differences(&open, &ours_open)) {
            report += &format!("{}: {line}\n", kicad.board.display());
        }
    }
    assert!(report.is_empty(), "\n{report}");
    assert!(number > 100, "KiCad found only {number} problems");
}

fn of_kicad(problems: Vec<Problem>, ours: &Problems) -> Problems {
    let mut found = Problems::new();
    for Problem { rule, items, measured } in problems {
        let is_known = BoardRule::ALL.iter().any(|known| known.key() == rule);
        // For a pair of items KiCad speaks of the copper and once more of a hole in it, or of the courtyards and once
        // more of the holes in them. Here that is one problem.
        let is_said = if OF_HOLES.iter().any(|of_holes| of_holes.key() == rule) {
            ours.contains_key(&(BoardRule::CourtyardsOverlap.key().to_owned(), items.clone()))
        } else {
            rule == BoardRule::HoleClearance.key() && ours.keys().any(|(other, pair)| *other != rule && *pair == items)
        };
        if is_known && !is_said {
            add(&mut found, rule, items, measured);
        }
    }
    found
}

fn of_allsmith(state: &BoardState, first: [i64; 2]) -> (Problems, BTreeMap<String, usize>) {
    let own = state.footprints[0].at;
    let sheet = Sheet { state, right: first[0] - own.x, down: first[1] + own.y };
    let (mut found, mut open) = (Problems::new(), BTreeMap::new());
    let copper = Copper::new(&state.board, &state.footprints).with_areas(&state.areas);
    for problem in check(state, &copper).into_iter().filter(|problem| !OURS_ALONE.contains(&problem.rule)) {
        if problem.rule == BoardRule::UnconnectedItems {
            *open.entry(sheet.net(problem.items[0])).or_default() += 1;
        } else {
            let named = |item: &BoardItem| match item.owner().filter(|_| OF_HOLES.contains(&problem.rule)) {
                Some(owner) => sheet.name(BoardItem::Footprint(owner)),
                None => sheet.name(*item),
            };
            let items = problem.items.iter().map(named).collect();
            add(&mut found, problem.rule.key().to_owned(), items, problem.sizes.map(|sizes| sizes.measured.mm()));
        }
    }
    (found, open)
}

fn add(problems: &mut Problems, rule: String, items: BTreeSet<String>, measured: Option<f64>) {
    let known = problems.entry((rule, items)).or_insert(measured);
    *known = known.zip(measured).map(|(known, measured)| known.min(measured)).or(*known);
}

fn differences(theirs: &Problems, ours: &Problems) -> Vec<String> {
    let mut lines = Vec::new();
    for (key, measured) in theirs {
        match ours.get(key) {
            None => lines.push(format!("only KiCad has {key:?} with {measured:?}")),
            // KiCad does not say how far apart things are that touch.
            Some(own) if own.zip(*measured).is_some_and(|(own, measured)| (own - measured).abs() > TOLERANCE) => {
                lines.push(format!("{key:?} has {measured:?} in KiCad, and {own:?} here"));
            }
            Some(_) => {}
        }
    }
    let alone = ours.iter().filter(|(key, _)| !theirs.contains_key(key));
    lines.extend(alone.map(|(key, measured)| format!("only allsmith has {key:?} with {measured:?}")));
    lines
}

fn open_differences(theirs: &BTreeMap<String, usize>, ours: &BTreeMap<String, usize>) -> Vec<String> {
    let nets: BTreeSet<_> = theirs.keys().chain(ours.keys()).collect();
    let counts = nets.into_iter().map(|net| (net, theirs.get(net), ours.get(net)));
    let different = counts.filter(|(_, theirs, ours)| theirs != ours);
    different
        .map(|(net, theirs, ours)| format!("{net:?} has {theirs:?} open connections in KiCad, {ours:?} here"))
        .collect()
}

/// Says what an item is in the same words as `checks.py`.
struct Sheet<'a> {
    state: &'a BoardState,
    right: i64,
    down: i64,
}

impl Sheet<'_> {
    fn at(&self, point: Point) -> String {
        format!("{},{}", point.x + self.right, self.down - point.y)
    }

    fn name(&self, item: BoardItem) -> String {
        let board = &self.state.board;
        match item {
            BoardItem::Track(id) => {
                let track = board.tracks.iter().find(|track| track.id == id).unwrap();
                let mut ends = [self.at(track.from), self.at(track.to)];
                ends.sort();
                format!("track {} {}", track.layer, ends.join(" "))
            }
            BoardItem::Via(id) => {
                let at = self.at(board.vias.iter().find(|via| via.id == id).unwrap().at);
                format!("via {at} {at}")
            }
            BoardItem::Area(id) => {
                let area = board.areas.iter().find(|area| area.id == id).unwrap();
                format!("area {}", self.at(area.outline[0]))
            }
            BoardItem::Footprint(owner) => {
                let footprint = self.state.footprints.iter().find(|footprint| footprint.owner == owner).unwrap();
                format!("footprint {} {}", footprint.reference, self.at(footprint.at))
            }
            BoardItem::Pad { owner, index } => {
                let footprint = self.state.footprints.iter().find(|footprint| footprint.owner == owner).unwrap();
                let pad = footprint.pad(index).unwrap();
                format!("pad {} {} {}", footprint.reference, pad.pad.number, self.at(pad.at))
            }
            BoardItem::Drawing(_) | BoardItem::Text(_) | BoardItem::Caption { .. } => "something drawn".to_owned(),
        }
    }

    fn net(&self, item: BoardItem) -> String {
        let board = &self.state.board;
        let net = match item {
            BoardItem::Track(id) => board.tracks.iter().find(|track| track.id == id).unwrap().net.as_ref(),
            BoardItem::Via(id) => board.vias.iter().find(|via| via.id == id).unwrap().net.as_ref(),
            BoardItem::Area(id) => board.areas.iter().find(|area| area.id == id).unwrap().kind.net(),
            BoardItem::Pad { owner, index } => {
                let footprint = self.state.footprints.iter().find(|footprint| footprint.owner == owner).unwrap();
                footprint.pad(index).unwrap().net
            }
            _ => None,
        };
        net.map(NetName::to_string).unwrap_or_default()
    }
}
