//! T-KICAD-04: what KiCad itself makes of the boards that we write.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use allsmith_electronics_model::{CopperLayer, Length, Minimums, NetName, Region, Rules, testing::large};
use allsmith_electronics_state::BoardState;
use allsmith_kicad_format::write_project;
use serde::Deserialize;

use super::{
    samples::{every_item, every_layer_used, own_rules, small, turned},
    support::{name, put_into, settled},
};
use crate::boards::{compare::differences, kicad::Demos, measured, ours, python::ask};

/// Works in KiCad's own Python.
const SCRIPT: &str = include_str!("opened.py");
/// More would hide the first ones, which usually explain the rest.
const SHOWN: usize = 20;
/// Of the surface of copper, because KiCad counts it in whole nanometres.
const SURFACE_ERROR: f64 = 1e-6;
/// In millimetres and degrees. A nanometre is 0.000001.
const ROUNDING: f64 = 0.000_001_5;

#[derive(Debug, Deserialize)]
struct Opened {
    /// By net.
    classes: BTreeMap<String, Class>,
    minimum: BTreeMap<String, i64>,
    filled: Vec<Filled>,
}

#[derive(Debug, PartialEq, Deserialize)]
struct Class {
    name: String,
    clearance: i64,
    track_width: i64,
    via_diameter: i64,
    via_hole: i64,
}

#[derive(Debug, Deserialize)]
struct Filled {
    area: String,
    layer: String,
    /// In square nanometres.
    surface: f64,
}

fn boards() -> Vec<(&'static str, Arc<BoardState>)> {
    let demos = Demos::copied();
    let names = ["pic_programmer", "complex_hierarchy"];
    let demo = |path: PathBuf| ours::settled(ours::read(&path).item);
    let sample = large::circuit();
    let own = [
        ("small", small()),
        ("every item", every_item()),
        ("two layers", turned(2)),
        ("six layers", turned(6)),
        ("32 layers", every_layer_used()),
        ("areas and rules", own_rules()),
        ("large", settled(&sample, large::board(&sample))),
    ];
    own.into_iter().chain(names.into_iter().zip(demos.named(&names).into_iter().map(demo))).collect()
}

/// Puts each board into a folder of its own.
pub fn saved(folder: &Path, boards: &[(&str, Arc<BoardState>)]) -> Vec<PathBuf> {
    let paths = boards.iter().enumerate().map(|(index, (_, state))| {
        let saved = write_project(&state.board.name, None, Some(state), &[]).unwrap();
        let folder = folder.join(index.to_string());
        put_into(&folder, &saved);
        folder.join(format!("{}.kicad_pcb", name(&saved)))
    });
    paths.collect()
}

fn list(name: &str, found: &[String]) -> String {
    if found.is_empty() {
        return String::new();
    }
    let shown: Vec<_> = found.iter().take(SHOWN).map(String::as_str).collect();
    format!("{name} has {} differences, such as\n  {}\n", found.len(), shown.join("\n  "))
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_kicad_04_a_board_that_we_write_is_the_same_for_kicad() {
    let folder = tempfile::tempdir().unwrap();
    let boards = boards();
    let paths = saved(folder.path(), &boards);
    let (kicad, remarks): (Vec<measured::MeasuredBoard>, _) = ask(measured::SCRIPT, &paths);
    assert_eq!(remarks, "");
    let found = boards
        .iter()
        .zip(&kicad)
        .map(|((name, state), kicad)| list(name, &differences(kicad, &ours::measured(state, kicad))));
    let report: String = found.collect();
    assert!(report.is_empty(), "\n{report}");
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_kicad_04_kicad_keeps_a_board_that_we_write_as_it_is() {
    let folder = tempfile::tempdir().unwrap();
    let boards = boards();
    let paths = saved(folder.path(), &boards);
    let (opened, remarks): (Vec<Opened>, _) = ask(SCRIPT, &paths);
    assert_eq!(remarks, "");
    let mut report = String::new();
    for (((name, state), path), opened) in boards.iter().zip(&paths).zip(&opened) {
        let mut found = changed_lines(path, state.board.copper_layers);
        found.extend(wrong_rules(state, opened));
        found.extend(wrong_fillings(state, opened));
        report += &list(name, &found);
    }
    assert!(report.is_empty(), "\n{report}");
}

/// KiCad sorts what it saves, so the order of the lines means nothing. How things are drawn is measured in the test above:
/// KiCad names other corners of a rectangle, makes a polygon of one that is turned, and starts curves elsewhere.
fn changed_lines(path: &Path, copper_layers: u8) -> Vec<String> {
    let again = path.with_file_name("again").join(path.file_name().unwrap());
    let [ours, theirs] = [path, &again].map(|path| fs::read_to_string(path).unwrap());
    // KiCad names the layers that the board has.
    let mut stack: Vec<String> = CopperLayer::stack(copper_layers).map(|layer| format!("\"{layer}\"")).collect();
    stack[1..].rotate_right(1);
    let ours = ours.replace("\t(layers \"*.Cu\")\n", &format!("\t(layers {})\n", stack.join(" ")));
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    ours.lines().for_each(|line| *counts.entry(line).or_default() += 1);
    let mut others = Vec::new();
    for line in theirs.lines() {
        match counts.get_mut(line) {
            Some(count) if *count > 0 => *count -= 1,
            _ => others.push(line),
        }
    }
    // It also notes which pieces of copper nothing is connected to, and finds that out anew each time.
    let expected =
        ["(generator ", "(fp_rect", "(fp_poly", "(pts", ")", "(start ", "(mid ", "(end ", "(xy ", "(island "];
    let is_expected = |line: &str| expected.iter().any(|start| line.trim_start().starts_with(start));
    let mut found = Vec::new();
    for line in counts.into_iter().flat_map(|(line, count)| std::iter::repeat_n(line, count)) {
        match others.iter().position(|other| is_rounded(line, other)) {
            Some(position) => {
                others.swap_remove(position);
            }
            None if is_expected(line) => {}
            None => found.push(format!("only we write {line}")),
        }
    }
    let others = others.into_iter().filter(|line| !is_expected(line));
    found.extend(others.map(|line| format!("KiCad writes {line}")));
    found
}

/// Whether the lines differ only in how numbers were rounded. KiCad counts from the corner of the page, and turns what it
/// saves back into its footprint.
fn is_rounded(line: &str, other: &str) -> bool {
    let (mut ours, mut theirs) = (line.split([' ', ')']), other.split([' ', ')']));
    loop {
        match (ours.next(), theirs.next()) {
            (None, None) => return true,
            (Some(word), Some(other)) if word == other => {}
            (Some(word), Some(other)) => match (word.parse::<f64>(), other.parse::<f64>()) {
                (Ok(number), Ok(other)) if (number - other).abs() < ROUNDING => {}
                _ => return false,
            },
            _ => return false,
        }
    }
}

fn wrong_rules(state: &BoardState, opened: &Opened) -> Vec<String> {
    let rules = &state.board.rules;
    let Minimums {
        clearance,
        track_width,
        via_diameter,
        hole,
        ring,
        copper_to_edge,
        copper_to_hole,
        hole_to_hole,
        spokes,
    } = rules.minimum;
    let lengths = [
        ("clearance", clearance),
        ("track_width", track_width),
        ("via_diameter", via_diameter),
        ("hole", hole),
        ("ring", ring),
        ("copper_to_edge", copper_to_edge),
        ("copper_to_hole", copper_to_hole),
        ("hole_to_hole", hole_to_hole),
    ];
    let mut ours: BTreeMap<String, i64> = lengths.map(|(name, length)| (name.to_owned(), length.nm())).into();
    ours.insert("spokes".into(), spokes.into());
    let mut found = Vec::new();
    if ours != opened.minimum {
        found.push(format!("the minimum is {:?}, not {ours:?}", opened.minimum));
    }
    let on_tracks = state.board.tracks.iter().filter_map(|track| track.net.as_ref());
    let on_pads = state.footprints.iter().flat_map(|placed| placed.nets.iter().flatten());
    let nets: BTreeSet<&NetName> = on_tracks.chain(on_pads).collect();
    for net in nets {
        let class = rules.class_of(Some(net));
        let own = rules.classes.iter().find(|named| named.nets.contains(net));
        let nm = Length::nm;
        let expected = Class {
            name: own.map_or(Rules::DEFAULT, |named| named.name.as_str()).to_owned(),
            clearance: nm(class.clearance),
            track_width: nm(class.track_width),
            via_diameter: nm(class.via_diameter),
            via_hole: nm(class.via_hole),
        };
        let written = net.as_str().replace('/', "{slash}");
        let theirs = opened.classes.get(&written);
        if theirs != Some(&expected) {
            found.push(format!("the class of {net} is {theirs:?}, not {expected:?}"));
        }
    }
    found
}

fn wrong_fillings(state: &BoardState, opened: &Opened) -> Vec<String> {
    let key = |area: &str, layer: &str| (area.to_owned(), layer.to_owned());
    let mut ours: BTreeMap<_, f64> = BTreeMap::new();
    for filled in state.areas.iter().filter(|filled| !filled.pieces.is_empty()) {
        // In square millimetres.
        let surface: f64 = filled.pieces.iter().map(Region::area).sum();
        *ours.entry(key(&filled.area.to_string(), &filled.layer.to_string())).or_default() += surface * 1e12;
    }
    let theirs = opened.filled.iter().map(|filled| (key(&filled.area, &filled.layer), filled.surface));
    let theirs: BTreeMap<_, f64> = theirs.collect();
    if !ours.keys().eq(theirs.keys()) {
        return vec![format!("the filled areas are {:?}, not {:?}", theirs.keys(), ours.keys())];
    }
    let pairs = ours.iter().zip(theirs.values());
    let wrong = pairs.filter(|((_, ours), theirs)| (*ours - *theirs).abs() > SURFACE_ERROR * *ours);
    wrong.map(|((area, ours), theirs)| format!("{area:?} is filled with {theirs}, not {ours}")).collect()
}
