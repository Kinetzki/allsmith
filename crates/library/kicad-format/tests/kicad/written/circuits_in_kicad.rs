//! T-KICAD-04: what KiCad itself makes of the circuits that we write.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    process::Command,
};

use allsmith_electronics_model::{Board, BoardOutline, Component, Point, Shape, testing::large};
use allsmith_electronics_state::{BoardRule, CircuitRule};
use allsmith_kicad_format::testing::kicad;
use serde_json::Value;

use super::{
    circuit_samples::{between_steps, shared_pins, strange, turned, wired},
    support::{Documents, documents_of, put_into, read_from},
};
use crate::schematics::{export, parts};

/// Two of KiCad's own, the second with a sheet that is used twice.
const DEMOS: [&str; 2] = ["ecc83/ecc83-pp.kicad_pro", "complex_hierarchy/complex_hierarchy.kicad_pro"];

/// Every one with its board.
fn circuits() -> Vec<(&'static str, Documents)> {
    let samples = [
        ("wires", wired()),
        ("turned symbols", turned()),
        ("several pages", shared_pins()),
        ("between KiCad's steps", between_steps()),
        ("strange names", strange()),
    ];
    let small = samples.into_iter().map(|(name, sample)| {
        // With room for eight components beside each other.
        let edge = Shape::Rectangle { from: Point::um(-20_000, -20_000), to: Point::um(120_000, 50_000) };
        let board = Board { outline: BoardOutline::Own { shapes: vec![edge] }, ..sample.board() };
        (name, documents_of(&sample, Some(board)))
    });
    let sample = large::circuit();
    let board = large::board(&sample);
    let demos = kicad().join("share/kicad/demos");
    let demos = DEMOS.map(|path| (path, Documents::from(read_from(&demos.join(path)))));
    small.chain([("large", documents_of(&sample, Some(board)))]).chain(demos).collect()
}

/// KiCad writes beside the files that it reads, so each run needs a folder of its own.
fn in_folder<T>(documents: &Documents, ask: impl FnOnce(&Path) -> T) -> T {
    let folder = tempfile::tempdir().unwrap();
    put_into(folder.path(), &documents.save());
    ask(folder.path())
}

/// By reference and number. An open pin has no net here, and one of its own in KiCad.
fn our_nets(documents: &Documents) -> BTreeMap<(String, String), Option<String>> {
    let state = documents.circuit();
    let mut nets = BTreeMap::new();
    for component in state.circuit.components.iter().filter(|component| component.presence.on_board) {
        let symbol = state.symbol_of(component).expect("the project has every symbol");
        let on_pages = component.units.iter().flat_map(|place| &symbol.units[usize::from(place.unit) - 1].pins);
        for pin in on_pages {
            let net = state.netlist.net_at(component.id, &pin.number).map(|net| net.name.to_string());
            nets.insert((component.reference.clone(), pin.number.clone()), net);
        }
    }
    nets
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_kicad_04_kicad_knows_every_part_and_the_net_of_every_pin() {
    let mut report = String::new();
    for (name, documents) in circuits() {
        let netlist = in_folder(&documents, |folder| export::netlist(&folder.join("Sample.kicad_sch")));
        let footprint = |component: &Component| {
            let found = documents.footprints.iter().find(|item| Some(item.id) == component.footprint);
            found.map(|footprint| format!("Sample:{}", footprint.name)).unwrap_or_default()
        };
        for difference in parts::differences(&documents.circuit().circuit, &footprint, &netlist.parts) {
            report += &format!("{name}: {difference}\n");
        }
        let mut theirs = BTreeMap::new();
        for net in netlist.nets {
            let is_open = net.name.starts_with("unconnected-(") && net.pins.len() == 1;
            let shown = (!is_open).then(|| net.name.replace("{slash}", "/"));
            theirs.extend(net.pins.into_iter().map(|pin| (pin, shown.clone())));
        }
        let ours = our_nets(&documents);
        let pins: BTreeSet<_> = ours.keys().chain(theirs.keys()).collect();
        for pin in pins.into_iter().filter(|pin| ours.get(*pin) != theirs.get(*pin)) {
            let nets = [&ours, &theirs].map(|nets| nets.get(pin));
            report += &format!("{name}: {pin:?} is on {:?} here and on {:?} in KiCad\n", nets[0], nets[1]);
        }
    }
    assert!(report.is_empty(), "\n{report}");
}

fn checked(command: &[&str], file: &Path) -> Value {
    let output = file.with_extension("json");
    let run = Command::new(kicad().join("bin/kicad-cli.exe"))
        .args(command)
        .args(["--severity-all", "--format", "json", "--output"])
        .args([&output, file])
        .output()
        .unwrap();
    assert!(run.status.success(), "KiCad cannot check: {}", String::from_utf8_lossy(&run.stderr));
    serde_json::from_slice(&fs::read(output).unwrap()).unwrap()
}

/// KiCad's check of a circuit says nothing about these, or counts them in another way. A pin without a pad comes up in
/// its check of the board, a name counts there at every place, and a pin and a wire that end off the grid count twice.
const COUNTED_OTHERWISE: [CircuitRule; 3] =
    [CircuitRule::PinWithoutPad, CircuitRule::LabelDangling, CircuitRule::EndpointOffGrid];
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
/// Neither program counts on for ever. This is where the first of them stops.
const MOST: usize = 199;
const SHOWN: usize = 10;

/// What breaks each rule.
type Findings = BTreeMap<String, Vec<String>>;

fn theirs<'v>(violations: impl IntoIterator<Item = &'v Value>) -> Findings {
    let mut findings = Findings::new();
    for found in violations {
        let rule = found["type"].as_str().unwrap().to_owned();
        findings.entry(rule).or_default().push(found.to_string());
    }
    findings
}

fn ours(problems: impl Iterator<Item = (&'static str, String)>) -> Findings {
    let mut findings = Findings::new();
    for (rule, text) in problems {
        findings.entry(rule.to_owned()).or_default().push(text);
    }
    findings
}

/// `rules` are those that both programs have and count alike.
fn differences(name: &str, rules: &[&str], ours: &Findings, theirs: &Findings) -> String {
    let found = |findings: &Findings, rule: &str| findings.get(rule).cloned().unwrap_or_default();
    let count = |findings: &Findings, rule: &str| found(findings, rule).len().min(MOST);
    let differs = |rule: &&&str| count(ours, rule) != count(theirs, rule);
    let shown = |findings: &Findings, rule: &str| {
        let mut found = found(findings, rule);
        let count = found.len();
        found.truncate(SHOWN);
        format!("{count}:\n    {}", found.join("\n    "))
    };
    let line =
        |rule: &str| format!("{name}: {rule}\n  here {}\n  in KiCad {}\n", shown(ours, rule), shown(theirs, rule));
    rules.iter().filter(differs).map(|rule| line(rule)).collect()
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_kicad_04_kicads_check_of_the_circuit_finds_what_ours_finds() {
    let mut report = String::new();
    let rules = CircuitRule::ALL.iter().filter(|rule| !COUNTED_OTHERWISE.contains(rule)).map(|rule| rule.key());
    let rules: Vec<&str> = rules.collect();
    for (name, documents) in circuits() {
        let found = in_folder(&documents, |folder| checked(&["sch", "erc"], &folder.join("Sample.kicad_sch")));
        let sheets = found["sheets"].as_array().unwrap();
        let theirs = theirs(sheets.iter().flat_map(|sheet| sheet["violations"].as_array().unwrap()));
        let state = documents.circuit();
        let mut ours = ours(state.problems.iter().map(|problem| (problem.rule.key(), problem.text.clone())));
        // Where a name stands beside everything, KiCad does not go on to count the pins that have it.
        let loose = ours.get(CircuitRule::LabelDangling.key()).cloned().unwrap_or_default();
        let loose: Vec<&str> =
            loose.iter().filter_map(|text| text.strip_suffix("is not connected to anything")).collect();
        if let Some(isolated) = ours.get_mut(CircuitRule::IsolatedPinLabel.key()) {
            isolated.retain(|text| !loose.iter().any(|name| text.starts_with(name)));
        }
        report += &differences(name, &rules, &ours, &theirs);
        for rule in [CircuitRule::LabelDangling, CircuitRule::EndpointOffGrid].map(|rule| rule.key()) {
            if ours.contains_key(rule) != theirs.contains_key(rule) {
                report += &format!("{name}: only one program finds {rule}\n");
            }
        }
    }
    assert!(report.is_empty(), "\n{report}");
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_kicad_04_kicads_check_of_the_board_finds_what_ours_finds() {
    let mut report = String::new();
    let rules: Vec<&str> =
        BoardRule::ALL.iter().filter(|rule| !OURS_ALONE.contains(rule)).map(|rule| rule.key()).collect();
    for (name, documents) in circuits() {
        let command = ["pcb", "drc", "--schematic-parity"];
        let found = in_folder(&documents, |folder| checked(&command, &folder.join("Sample.kicad_pcb")));
        let list = |name: &str| found[name].as_array().unwrap();
        let is_missing_pad =
            |found: &&Value| found["description"].as_str().unwrap().starts_with("No pad found for pin ");
        let (missing, others): (Vec<_>, Vec<_>) = list("schematic_parity").iter().partition(is_missing_pad);
        for difference in others {
            report += &format!("{name}: board and schematic differ for KiCad: {difference}\n");
        }
        let missing: BTreeSet<_> = missing.iter().map(|found| found["items"][0]["description"].to_string()).collect();
        let circuit = documents.circuit();
        let without = circuit.problems.iter().filter(|problem| problem.rule == CircuitRule::PinWithoutPad).count();
        if missing.len() != without {
            report += &format!("{name}: {without} components have a pin without a pad, for KiCad {missing:?}\n");
        }
        let theirs = theirs(list("violations").iter().chain(list("unconnected_items")));
        let state = documents.board().unwrap();
        let ours = ours(state.problems.iter().map(|problem| (problem.rule.key(), problem.text.clone())));
        report += &differences(name, &rules, &ours, &theirs);
    }
    assert!(report.is_empty(), "\n{report}");
}
