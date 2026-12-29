//! T-FAB-12: the job file, against the specification of revision 2020.08.

use std::sync::Arc;

use allsmith_electronics_model::{testing::via, *};
use allsmith_electronics_state::Outline;
use allsmith_fabrication_writer::{jlcpcb, package};
use serde_json::{Value, json};

use crate::{
    bench::{Bench, long, mm},
    reader::Package,
};

const NOTE: &str = "Finished thickness, plating included";

fn job(package: &Package) -> Value {
    serde_json::from_str(package.text("job.gbrjob")).unwrap()
}

/// What is listed of one key, with nothing where an entry does not have it.
fn all<'a>(list: &'a Value, key: &str) -> Vec<&'a Value> {
    list.as_array().unwrap().iter().map(|entry| &entry[key]).collect()
}

#[test]
fn t_fab_12_a_job_file_says_all_that_is_known_and_nothing_else() {
    let picture = |name: &str, function: &str, polarity: &str| {
        json!({
            "Path": format!("Main-{name}.gbr"),
            "FileFunction": function,
            "FilePolarity": polarity,
            "FileFormat": "Gerber",
        })
    };
    let holes = |name: &str, function: &str| {
        json!({
            "Path": format!("Main-{name}.drl"),
            "FileFunction": function,
            "FileFormat": "NC",
        })
    };
    let expected = json!({
        "Header": {
            "GenerationSoftware": {
                "Vendor": "allsmith",
                "Application": "allsmith",
                "Version": env!("CARGO_PKG_VERSION"),
            },
        },
        "GeneralSpecs": {
            "Size": { "X": 50.0, "Y": 30.0 },
            "LayerNumber": 2,
            "BoardThickness": 1.6,
        },
        "MaterialStackup": [
            { "Type": "Legend" },
            { "Type": "SolderMask" },
            { "Type": "Copper", "Name": "F.Cu", "Thickness": 0.035, "Note": NOTE },
            { "Type": "Dielectric" },
            { "Type": "Copper", "Name": "B.Cu", "Thickness": 0.035, "Note": NOTE },
            { "Type": "SolderMask" },
            { "Type": "Legend" },
        ],
        "FilesAttributes": [
            picture("F_Cu", "Copper,L1,Top", "Positive"),
            picture("B_Cu", "Copper,L2,Bot", "Positive"),
            picture("F_Mask", "Soldermask,Top", "Negative"),
            picture("F_Paste", "Paste,Top", "Positive"),
            picture("F_Silkscreen", "Legend,Top", "Positive"),
            picture("B_Mask", "Soldermask,Bot", "Negative"),
            picture("B_Paste", "Paste,Bot", "Positive"),
            picture("B_Silkscreen", "Legend,Bot", "Positive"),
            picture("Edge_Cuts", "Profile,NP", "Positive"),
            holes("PTH", "Plated,1,2,PTH"),
            holes("NPTH", "NonPlated,1,2,NPTH"),
        ],
    });
    assert_eq!(job(&Bench::new(2).package()), expected);
}

#[test]
fn t_fab_12_the_layers_are_listed_from_front_to_back_with_the_thickness_of_their_copper() {
    let thick = CopperThickness { outer: long(0.07), inner: long(0.035) };
    let odd = CopperThickness { outer: long(0.0152), inner: long(0.105) };
    let cases = [
        (2, CopperThickness::USUAL, vec![0.035, 0.035]),
        (4, CopperThickness::USUAL, vec![0.035, 0.0175, 0.0175, 0.035]),
        (4, thick, vec![0.07, 0.035, 0.035, 0.07]),
        (6, odd, vec![0.0152, 0.105, 0.105, 0.105, 0.105, 0.0152]),
    ];
    for (count, copper_thickness, expected) in cases {
        let mut bench = Bench::new(count);
        bench.board.copper_thickness = copper_thickness;
        let job = job(&bench.package());
        assert_eq!(job["GeneralSpecs"]["LayerNumber"], count);
        let stackup = &job["MaterialStackup"];
        let inside = ["Copper", "Dielectric"].repeat(expected.len());
        let types = [&["Legend", "SolderMask"], &inside[..inside.len() - 1], &["SolderMask", "Legend"]].concat();
        assert_eq!(all(stackup, "Type"), types);
        let copper = stackup.as_array().unwrap().iter().filter(|layer| layer["Type"] == "Copper").cloned();
        let expected = CopperLayer::stack(count).zip(expected).map(|(layer, thickness)| {
            json!({ "Type": "Copper", "Name": layer.to_string(), "Thickness": thickness, "Note": NOTE })
        });
        assert_eq!(copper.collect::<Vec<_>>(), expected.collect::<Vec<_>>());
    }
}

/// Both would be a puzzle to whoever makes the board if they did not say the same.
#[test]
fn t_fab_12_every_picture_and_drill_file_is_listed_with_what_it_says_about_itself() {
    let mut bench = Bench::new(6);
    let [first, second] = [1, 2].map(|number| CopperLayer::inner(number).unwrap());
    for (from, to) in [(CopperLayer::FRONT, first), (first, second)] {
        bench.board.vias.push(Arc::new(Via { from, to, ..Via::clone(&via("GND", mm(5.0, 5.0))) }));
    }
    let package = bench.package();
    let files = &job(&package)["FilesAttributes"];
    let is_listed = |name: &&String| name.ends_with(".gbr") || name.ends_with(".drl");
    assert_eq!(all(files, "Path"), package.names.iter().filter(is_listed).collect::<Vec<_>>());
    assert_eq!(files.as_array().unwrap().len(), 6 + 7 + 4);
    for file in files.as_array().unwrap() {
        let path = file["Path"].as_str().unwrap();
        let text = package.text(path.strip_prefix("Main-").unwrap());
        let said = |attribute: &str| {
            let (_, value) = text.lines().find_map(|line| line.split_once(&format!("TF.{attribute},")))?;
            Some(json!(value.trim_end_matches("*%")))
        };
        assert_eq!(Some(&file["FileFunction"]), said("FileFunction").as_ref(), "{path}");
        assert_eq!(file.get("FilePolarity"), said("FilePolarity").as_ref(), "{path}");
        let format = if path.ends_with(".drl") { "NC" } else { "Gerber" };
        assert_eq!(file["FileFormat"], format, "{path}");
    }
}

#[test]
fn t_fab_12_the_size_is_that_of_the_box_around_the_edge() {
    let mut bench = Bench::new(2);
    let edge = vec![mm(-10.0, 5.0), mm(2.5, -7.25), mm(20.000_001, 5.0), mm(2.5, 40.0)];
    bench.outline = Outline::Closed { edge, cutouts: vec![vec![mm(0.0, 5.0), mm(1.0, 5.0), mm(1.0, 6.0)]] };
    bench.board.thickness = long(0.8);
    let specs = &job(&bench.package())["GeneralSpecs"];
    assert_eq!(specs, &json!({ "Size": { "X": 30.000_001, "Y": 47.25 }, "LayerNumber": 2, "BoardThickness": 0.8 }));
}

#[test]
fn t_fab_12_a_hostile_name_reaches_the_job_file_only_as_part_of_the_names_of_files() {
    for name in ["\"},\"Header\":{", "../../etc/passwd", "a\nb\\", "\u{1F600}\u{202E}"] {
        let mut bench = Bench::new(2);
        bench.board.name = name.into();
        let package = bench.package();
        assert!(package.text("job.gbrjob").is_ascii() && !package.text("job.gbrjob").contains(name), "{name:?}");
        let paths = &job(&package)["FilesAttributes"];
        assert!(all(paths, "Path").iter().all(|path| package.names.iter().any(|name| *path == name)), "{name:?}");
    }
}

#[test]
fn t_fab_12_the_same_board_gives_the_same_bytes_and_jlcpcb_gets_no_job_file() {
    let mut bench = Bench::new(4);
    bench.board.copper_thickness = CopperThickness { outer: long(0.07), inner: long(0.035) };
    let state = bench.state();
    assert_eq!(package(&state, None).unwrap(), package(&state, None).unwrap());
    let order = jlcpcb(&state, None).unwrap();
    let names = Package::open(&order.files["gerbers.zip"]).names;
    assert!(names.iter().all(|name| !name.ends_with(".gbrjob")), "{names:?}");
}
