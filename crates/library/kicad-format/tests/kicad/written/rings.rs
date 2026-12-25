//! T-KICAD-14: vias that have a ring of copper only where something is joined to them.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
};

use allsmith_electronics_model::{CopperLayer, Via, ViaRings};
use allsmith_electronics_state::BoardState;
use allsmith_kicad_format::write_project;
use serde::Deserialize;

use super::support::{name, put_into, read_again};
use crate::boards::{ours, python::ask};

/// Works in KiCad's own Python.
const SCRIPT: &str = include_str!("rings.py");

/// What the settings are called in a file, and how they are read.
const SETTINGS: [(&str, ViaRings); 4] = [
    ("(remove_unused_layers no)", ViaRings::All),
    ("(remove_unused_layers yes) (keep_end_layers no)", ViaRings::Joined),
    ("(remove_unused_layers yes) (keep_end_layers yes)", ViaRings::JoinedAndEnds),
    ("(start_end_only yes)", ViaRings::JoinedAndEnds),
];
/// Of the last setting, whose rings KiCad leaves out even where something is joined.
const ONLY_ENDS: usize = 3;

/// In millimetres on KiCad's sheet, from the middle of a via.
type Place = [f64; 2];
/// From the origin of the board, in nanometres and with y pointing up.
type At = [i64; 2];

#[derive(Deserialize)]
struct Rings {
    opened: Vec<Ringed>,
    filled: Vec<Ringed>,
}

#[derive(Deserialize)]
struct Ringed {
    at: At,
    net: String,
    layers: Vec<String>,
}

/// What lies around a via. Its ring reaches 0.4 mm from its middle, and its hole 0.2 mm.
struct Around {
    middle: Place,
    items: String,
}

impl Around {
    fn at(&self, [x, y]: Place) -> String {
        format!("{} {}", self.middle[0] + x, self.middle[1] + y)
    }

    fn track(&mut self, net: &str, layer: &str, from: Place, to: Place) {
        let [from, to] = [from, to].map(|place| self.at(place));
        self.items += &format!("(segment (start {from}) (end {to}) (width 0.1) (layer \"{layer}\") (net \"{net}\"))\n");
    }

    fn area(&mut self, net: &str, left: f64, priority: u32) {
        let corners = [[left, -4.0], [4.0, -4.0], [4.0, 4.0], [left, 4.0]].map(|corner| self.at(corner));
        let corners = corners.map(|corner| format!("(xy {corner})")).join(" ");
        self.items += &format!(
            "(zone (net \"{net}\") (layer \"In1.Cu\") (priority {priority}) (connect_pads (clearance 0.2)) \
             (min_thickness 0.2) (fill yes (thermal_gap 0.3) (thermal_bridge_width 0.3)) (polygon (pts {corners})))\n"
        );
    }

    /// KiCad gives copper the net of what it touches, unless a pad holds the other net as well.
    fn pad(&mut self, net: &str, at: Place, kind: &str) {
        let at = self.at(at);
        self.items += &format!(
            "(footprint \"P\" (layer \"F.Cu\") (at {at}) (property \"Reference\" \"P\" (at 0 0) (layer \"F.SilkS\")) \
             (pad \"1\" {kind} (net \"{net}\")))\n"
        );
    }

    fn via(&mut self, net: &str, at: Place, settings: &str) {
        let at = self.at(at);
        self.items +=
            &format!("(via (at {at}) (size 0.8) (drill 0.4) (layers \"F.Cu\" \"B.Cu\") {settings} (net \"{net}\"))\n");
    }
}

const ON_FRONT: &str = "smd circle (at 0 0) (size 1 1) (layers \"F.Cu\")";
const ON_INNER: &str = "smd circle (at 0 0) (size 1 1) (layers \"In1.Cu\")";
const THROUGH: &str = "thru_hole circle (at 0 0) (size 1.6 1.6) (drill 0.8) (layers \"*.Cu\")";

/// Its name, the net of the via, and what is around it.
type Case = (&'static str, &'static str, fn(&mut Around));

const CASES: &[Case] = &[
    ("nothing", "A", |_| {}),
    ("a track to its middle", "A", |around| around.track("A", "In1.Cu", [3.0, 0.0], [0.0, 0.0])),
    ("a track to the edge of its hole", "A", |around| around.track("A", "In1.Cu", [3.0, 0.0], [0.24, 0.0])),
    ("a track that only meets the ring", "A", |around| around.track("A", "In1.Cu", [3.0, 0.0], [0.35, 0.0])),
    ("a track over its hole", "A", |around| around.track("A", "In2.Cu", [3.0, 0.1], [-3.0, 0.1])),
    ("a track without a net to one without a net", "", |around| {
        around.track("", "In1.Cu", [3.0, 0.0], [0.0, 0.0]);
    }),
    ("a track of another net", "A", |around| {
        around.pad("A", [0.0, 3.0], ON_FRONT);
        around.track("A", "F.Cu", [0.0, 3.0], [0.0, 0.0]);
        around.pad("B", [3.0, 0.0], ON_INNER);
        around.track("B", "In1.Cu", [3.0, 0.0], [0.0, 0.0]);
    }),
    ("a via over its hole", "A", |around| around.via("A", [0.5, 0.0], SETTINGS[0].0)),
    ("a via that both leave a ring out", "A", |around| around.via("A", [0.5, 0.0], SETTINGS[1].0)),
    ("a via whose ring just meets the ring", "A", |around| around.via("A", [0.8, 0.0], SETTINGS[0].0)),
    ("a drilled pad", "A", |around| around.pad("A", [0.9, 0.0], THROUGH)),
    ("a pad on the front", "A", |around| around.pad("A", [0.6, 0.0], ON_FRONT)),
    ("an area", "A", |around| around.area("A", -4.0, 0)),
    ("an area that only meets the ring", "A", |around| around.area("A", 0.3, 0)),
    ("an area without a net around one without a net", "", |around| around.area("", -4.0, 0)),
    ("an area of another net", "A", |around| around.area("B", -4.0, 0)),
    ("an area below one of another net", "A", |around| {
        around.area("A", -4.0, 0);
        around.area("B", -3.0, 1);
    }),
    ("an area above one of another net", "A", |around| {
        around.area("B", -4.0, 0);
        around.area("A", -3.0, 1);
    }),
];

/// Between the vias of two cases or settings.
const STEP: i64 = 10_000_000;

/// The columns are the settings, and the rows the cases.
fn middle(setting: usize, case: usize) -> At {
    [STEP * setting as i64, -STEP * case as i64]
}

fn on_sheet([x, y]: At) -> Place {
    [100.0 + x as f64 / 1e6, 100.0 - y as f64 / 1e6]
}

/// Of KiCad 10, with its origin where the first via is.
fn board() -> String {
    let mut items = String::new();
    for (row, (_, net, draw)) in CASES.iter().enumerate() {
        for (column, (settings, _)) in SETTINGS.iter().enumerate() {
            let mut around = Around { middle: on_sheet(middle(column, row)), items: String::new() };
            around.via(net, [0.0, 0.0], settings);
            draw(&mut around);
            items += &around.items;
        }
    }
    format!(
        "(kicad_pcb (version 20260206) (generator \"pcbnew\") (general (thickness 1.6)) \
         (layers (0 \"F.Cu\" signal) (4 \"In1.Cu\" signal) (6 \"In2.Cu\" signal) (2 \"B.Cu\" signal) \
         (25 \"Edge.Cuts\" user)) (setup (aux_axis_origin 100 100))\n\
         (gr_rect (start 90 90) (end 140 {}) (stroke (width 0.1) (type solid)) (fill no) (layer \"Edge.Cuts\"))\n\
         {items})",
        100 + 10 * CASES.len()
    )
}

/// The net, and a mark for each layer.
type ByPlace = BTreeMap<At, (String, String)>;

fn marks(has_ring: impl Fn(CopperLayer) -> bool) -> String {
    CopperLayer::stack(4).map(|layer| if has_ring(layer) { 'x' } else { '.' }).collect()
}

fn of_kicad(vias: &[Ringed]) -> ByPlace {
    let marks = |via: &Ringed| marks(|layer| via.layers.contains(&layer.to_string()));
    vias.iter().map(|via| (via.at, (via.net.clone(), marks(via)))).collect()
}

fn of_ours(state: &BoardState) -> ByPlace {
    let marks = |via: &Via| marks(|layer| state.has_ring(via, layer));
    let net = |via: &Via| via.net.as_ref().map(ToString::to_string).unwrap_or_default();
    state.board.vias.iter().map(|via| ([via.at.x, via.at.y], (net(via), marks(via)))).collect()
}

fn settings_of(state: &BoardState) -> BTreeMap<At, ViaRings> {
    state.board.vias.iter().map(|via| ([via.at.x, via.at.y], via.rings)).collect()
}

fn case_at([x, y]: At) -> String {
    let [column, row] = [x, -y].map(|along| (along as f64 / STEP as f64).round() as usize);
    format!("{} with {}", CASES[row].0, SETTINGS[column].0)
}

#[track_caller]
fn assert_same(what: &str, kicad: &ByPlace, ours: &ByPlace) {
    assert!(kicad.keys().eq(ours.keys()), "{what}");
    let others = kicad.iter().filter(|(at, rings)| ours[*at] != **rings);
    let others: Vec<_> =
        others.map(|(at, kicad)| format!("{}: {kicad:?} in KiCad, {:?} here", case_at(*at), ours[at])).collect();
    assert!(others.is_empty(), "{what}\n{}", others.join("\n"));
}

#[test]
fn t_kicad_14_each_via_keeps_its_setting() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("rings.kicad_pcb");
    fs::write(&path, board()).unwrap();
    let state = ours::settled(ours::read(&path).item);
    let settings = settings_of(&state);
    for row in 0..CASES.len() {
        for (column, (_, expected)) in SETTINGS.iter().enumerate() {
            let at = middle(column, row);
            assert_eq!(settings[&at], *expected, "{}", case_at(at));
        }
    }
    let saved = write_project("rings", None, Some(&state), &[]).unwrap();
    let again = ours::state(read_again(&saved).item);
    assert_eq!(settings_of(&again), settings);
    assert_eq!(of_ours(&again), of_ours(&state));
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_kicad_14_kicad_sees_rings_where_we_do() {
    let folder = tempfile::tempdir().unwrap();
    let theirs = folder.path().join("rings.kicad_pcb");
    fs::write(&theirs, board()).unwrap();
    let state = ours::settled(ours::read(&theirs).item);
    let saved = write_project("written", None, Some(&state), &[]).unwrap();
    put_into(folder.path(), &saved);
    let written = folder.path().join(format!("{}.kicad_pcb", name(&saved)));
    let (rings, _): (Vec<Rings>, _) = ask(SCRIPT, &[theirs, written]);
    let [theirs, written] = &rings[..] else { panic!("there are two boards") };
    let ours = of_ours(&state);

    // From KiCad's file. There, one setting never gives a ring to an inner layer.
    let is_only_ends = |at: &At| at[0] >= middle(ONLY_ENDS, 0)[0];
    let (only_ends, others): (ByPlace, ByPlace) =
        of_kicad(&theirs.filled).into_iter().partition(|(at, _)| is_only_ends(at));
    let ours_of = |wanted: bool| -> ByPlace {
        ours.iter().filter(|(at, _)| is_only_ends(at) == wanted).map(|(at, rings)| (*at, rings.clone())).collect()
    };
    assert_same("KiCad's file", &others, &ours_of(false));
    let patterns: BTreeSet<&str> = only_ends.values().map(|(_, marks)| marks.as_str()).collect();
    assert!(patterns.contains("x..x"), "{patterns:?}");

    // From the one that we wrote, already before KiCad fills anything.
    assert_same("our file", &of_kicad(&written.opened), &ours);
    assert_same("our file, filled", &of_kicad(&written.filled), &ours);
    let patterns: BTreeSet<&str> = ours.values().map(|(_, marks)| marks.as_str()).collect();
    assert_eq!(patterns, BTreeSet::from(["....", ".x..", "..x.", "x...", "x..x", "x.xx", "xx.x", "xxxx"]));
}
