//! T-LIB-21: symbols of the user's own library, whose models KiCad has to find, too.

use std::{collections::BTreeMap, fs, sync::Arc};

use allsmith_electronics_model::{
    Behavior, ComponentSimulation, DataSheet, ModelCopy, Quantity, SimulationModel, SimulationModelId, Symbol,
    SymbolId,
    testing::{
        Sample,
        simulating::{diode, model_from_file, transistor},
    },
};
use allsmith_kicad_format::{ModelPlace, PartModel, SavedSymbol, Source, read_symbol_files, write_symbol_with_model};

use super::{
    circuit_samples::component,
    support::{documents_of, file, put_into},
};
use crate::schematics::export;

fn copy(pairs: &[(&str, &str)]) -> ModelCopy {
    pairs.iter().map(|(pin, number)| ((*pin).to_owned(), (*number).to_owned())).collect()
}

fn bc847(gain: &str) -> PartModel {
    let model = format!(".model BC847 NPN(BF={gain})");
    let lines = [".subckt BC847 C B E", "Q1 C B E BC847", &model, ".ends BC847"];
    let copies = vec![copy(&[("C", "2"), ("B", "1"), ("E", "3")])];
    PartModel { model: model_from_file("BC847", &["C", "B", "E"], &lines), copies }
}

/// Components, and the symbols that they are made from, as those lie in a library with its models in `folder`.
fn own_parts(folder: &str) -> [(&'static str, Symbol, SavedSymbol); 3] {
    let [forward_voltage, forward_current] = [2.0, 0.02].map(|value| Quantity::try_from(value).unwrap());
    let led = SimulationModel {
        id: SimulationModelId::new(),
        name: "Red".into(),
        behavior: Behavior::DataSheet(DataSheet::Led { forward_voltage, forward_current }),
    };
    let led = PartModel { model: led, copies: vec![copy(&[("A", "2"), ("K", "1")])] };
    let mut others = Vec::new();
    let parts = [
        ("Q1", "BC847", transistor(), bc847("200")),
        ("Q2", "BC847/40", transistor(), bc847("400")),
        ("D1", "Red", diode(), led),
    ];
    parts.map(|(reference, name, symbol, model)| {
        let symbol = Symbol { id: SymbolId::new(), name: name.into(), ..symbol };
        let saved = write_symbol_with_model(&symbol, "", &model, folder, &others).unwrap();
        others.push((saved.symbol.name.clone(), saved.model.clone()));
        (reference, symbol, saved)
    })
}

fn connected(sample: Sample) -> Sample {
    sample
        .connect("OUT", &[("Q1", "2"), ("Q2", "2"), ("D1", "2")])
        .connect("IN", &[("Q1", "1"), ("Q2", "1")])
        .connect("GND", &[("Q1", "3"), ("Q2", "3"), ("D1", "1")])
}

/// What KiCad gives to a component when somebody places the symbol.
fn fields(symbol: &str) -> BTreeMap<String, String> {
    let fields = symbol.split("(property \"Sim.").skip(1).map(|rest| rest.split('"'));
    fields.map(|mut words| (format!("Sim.{}", words.next().unwrap()), words.nth(1).unwrap().to_owned())).collect()
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_lib_21_kicad_finds_the_models_of_own_symbols() {
    let folder = tempfile::tempdir().unwrap();
    let models = folder.path().join("My parts/Own.models");
    fs::create_dir_all(&models).unwrap();
    let parts = own_parts(&models.display().to_string().replace('\\', "/"));
    let mut sample = Sample::new();
    for (reference, symbol, SavedSymbol { symbol: saved, model }) in &parts {
        fs::write(models.join(format!("{}.lib", saved.name)), model).unwrap();
        sample.symbols.push(Arc::new(symbol.clone()));
        sample = sample.with(&symbol.name, &[*reference]);
        component(&mut sample, reference).fields = fields(&saved.text);
    }

    let project = folder.path().join("project");
    put_into(&project, &documents_of(&connected(sample), None).save());
    let circuit = export::circuit(&project.join("Sample.kicad_sch"));
    let words = |line: &str| line.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut calls: Vec<String> = circuit.lines().filter(|line| line.starts_with('X')).map(words).collect();
    calls.sort();
    assert_eq!(calls, ["XD1 OUT GND Red", "XQ1 OUT IN GND BC847", "XQ2 OUT IN GND BC847_2"], "{circuit}");
    for (_, _, saved) in &parts {
        assert!(circuit.contains(&format!("Own.models/{}.lib\"", saved.symbol.name)), "{circuit}");
    }
}

/// The path of the library has the name of its owner in it.
#[test]
fn t_lib_21_a_project_does_not_tell_where_the_library_lies() {
    const FOLDER: &str = "C:/Users/Somebody/Documents/Own.models";
    let mut sample = Sample::new();
    for (reference, _, SavedSymbol { symbol: saved, model }) in own_parts(FOLDER) {
        let path = format!("{FOLDER}/{}.lib", saved.name);
        assert!(saved.text.contains(&path), "{}", saved.text);
        // As the library reads the symbol for whoever takes it.
        let read = read_symbol_files(&[Source { file: &saved.name, text: &saved.text }]).remove(0).unwrap().item;
        let files = |place: ModelPlace<'_>| {
            assert_eq!(place, ModelPlace::Project(&path));
            Ok(model.clone().into_bytes())
        };
        let PartModel { model, copies } = read.simulation.model(&read.part, &files).unwrap().unwrap();
        let name = read.part.name.clone();
        sample.symbols.push(Arc::new(read.part));
        sample = sample.with(&name, &[reference]);
        component(&mut sample, reference).simulation = Some(ComponentSimulation::Model { model: model.id, copies });
        sample.simulation_models.push(Arc::new(model));
    }
    let sample = connected(sample);

    let Sample { symbols, simulation_models, circuit, .. } = &sample;
    let documents = serde_json::to_string(&(symbols, simulation_models, circuit)).unwrap();
    assert!(!documents.contains("Somebody"), "{documents}");
    let saved = documents_of(&sample, None).save();
    for written in &saved.files {
        let text = String::from_utf8_lossy(&written.bytes);
        assert!(!text.contains("Somebody"), "{}: {text}", written.path);
    }
    let page = file(&saved, "Sample.kicad_sch").unwrap();
    assert_eq!(page.matches("(property \"Sim.Library\" \"Sample.models/").count(), 3, "{page}");
}
