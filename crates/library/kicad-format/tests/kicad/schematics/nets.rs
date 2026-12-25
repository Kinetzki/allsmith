//! T-KICAD-01: every pin is on the net on which KiCad has it. T-KICAD-10: nets are called as in KiCad.

use std::{collections::BTreeMap, fs};

use super::{
    cases::{self, Case},
    compare::{differences, our_nets},
    export,
    support::{PROJECT, files, read, sheet},
};

/// As they are written in the case: `R1-2 R2-1`, or `VCC: R1-1` where the case has that name.
fn nets(case: &Case) -> Vec<String> {
    let mut by_name: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for ((reference, number), name) in our_nets(&read(&case.files).unwrap().item) {
        by_name.entry(name).or_default().push(format!("{reference}-{number}"));
    }
    let is_named =
        |pins: &str| case.nets.iter().any(|net| net.split_once(": ").is_some_and(|(_, named)| named == pins));
    let shown = by_name.into_iter().filter_map(|(name, mut pins)| {
        pins.sort();
        let list = pins.join(" ");
        if is_named(&list) { Some(format!("{name}: {list}")) } else { (pins.len() > 1).then_some(list) }
    });
    let mut shown: Vec<_> = shown.collect();
    shown.sort();
    shown
}

#[test]
fn t_kicad_10_small_schematics_have_the_right_nets_and_names() {
    for case in cases::all().into_iter().chain([cases::wires_on_each_other()]) {
        let mut expected = case.nets.to_vec();
        expected.sort_unstable();
        assert_eq!(nets(&case), expected, "{}", case.about);
    }
}

/// Without this, the test above could expect what KiCad does not do.
#[test]
#[ignore = "needs KiCad 10"]
fn t_kicad_01_small_schematics_have_the_same_nets_in_kicad() {
    let folder = tempfile::tempdir().unwrap();
    let mut report = String::new();
    for (index, case) in cases::all().into_iter().enumerate() {
        let folder = folder.path().join(index.to_string());
        fs::create_dir(&folder).unwrap();
        for (file, text) in &case.files {
            fs::write(folder.join(file), text).unwrap();
        }
        let kicad = export::netlist(&folder.join(format!("{PROJECT}.kicad_sch")));
        for difference in differences(&read(&case.files).unwrap().item, &kicad) {
            report += &format!("{}: {difference}\n", case.about);
        }
    }
    assert!(report.is_empty(), "{report}");
}

/// For KiCad, `+5V` above the sheet wins at the hidden pin `VCC` in it, and what is called `VCC` elsewhere stays apart.
/// Our netlister always takes the pin for a part of `VCC` (A121).
#[test]
fn a_hidden_supply_pin_with_another_supply_above_its_sheet_joins_both() {
    let files = files([
        sheet(PROJECT)
            .part("R", "R1", (10, 10))
            .supply("VCC", "+5V", (12, 10))
            .wire((12, 10), (40, 10))
            .within("S", "sub", (40, 8), &[("IN", 2)])
            .part("R", "R2", (10, 40))
            .supply("VCC", "VCC", (8, 40)),
        sheet("sub").part("Chip", "U1", (10, 12)).upwards("IN", (10, 10)),
    ]);
    let reading = read(&files).unwrap();
    let ours = our_nets(&reading.item);
    let net = |reference: &str, number: &str| &ours[&(reference.to_owned(), number.to_owned())];
    assert_eq!((net("R1", "2"), net("R2", "1")), (net("U1", "2"), net("U1", "2")));
    let listed: Vec<_> = reading.left_out.iter().map(|loss| (loss.what.as_str(), loss.count)).collect();
    assert!(listed.contains(&("hidden supply pins that join two nets", 1)), "{listed:?}");
}
