use allsmith_electronics_model::{
    files::DocumentFile,
    testing::{
        Sample, every_board_item, every_circuit_item,
        simulating::{every_test_setup, model_from_file, models_from_values},
    },
    *,
};

fn round_trip<T: DocumentFile + PartialEq + std::fmt::Debug>(document: &T) -> String {
    let text = files::write(document);
    let again: T = files::read("file.json", &text).unwrap();
    assert_eq!(&again, document);
    assert_eq!(files::write(&again), text);
    text
}

#[test]
fn every_kind_of_document_comes_back_from_its_text() {
    let sample = every_circuit_item();
    sample.symbols.iter().for_each(|symbol| drop(round_trip(&**symbol)));
    sample.footprints.iter().for_each(|footprint| drop(round_trip(&**footprint)));
    let text = round_trip(&sample.circuit);
    assert!(text.lines().any(|line| line == "      \"reference\": \"R1\","), "{text}");

    let setups = every_test_setup().into_iter().map(std::sync::Arc::new).collect();
    round_trip(&Circuit { test_setups: setups, ..sample.circuit.clone() });

    let text = round_trip(&every_board_item(&sample));
    let tracks = text.lines().filter(|line| line.contains("\"width\": 0.2, \"from\": ["));
    assert_eq!(tracks.count(), 2, "one line for each track:\n{text}");
    let empty = round_trip(&Board::new(BoardId::new(), "Empty", None));
    assert!(empty.contains("  \"areas\": [],\n"), "{empty}");
}

#[test]
fn the_text_of_a_simulation_model_stands_line_by_line_in_its_file() {
    models_from_values().iter().for_each(|model| drop(round_trip(model)));
    let mut model = model_from_file("LM358", &["1", "2"], &[".subckt LM358 1 2", "r1 1 2 {r}", ".ends"]);
    let Behavior::File(text) = &mut model.behavior else { panic!("{model:?}") };
    text.values.insert("r".into(), Quantity::try_from(4.7).unwrap());
    let text = round_trip(&model);
    assert!(text.contains("\n      \"r1 1 2 {r}\",\n      \".ends\"\n"), "{text}");
}

#[test]
fn a_damaged_file_is_named_with_the_reason() {
    let sample = Sample::new().with("R", &["R1"]);
    let text = files::write(&sample.circuit);
    let broken = [
        ("\"mirrored\": false", "\"mirrored\": 3", "expected a boolean"),
        ("\"unit\": 1", "\"unit\": 0", "components[0].units[0].unit"),
        ("101.6", "2000.1", "2000 mm of the origin"),
        ("\"fitted\"", "\"fited\"", "unknown field `fited`"),
    ];
    for (from, to, expected) in broken {
        assert!(text.contains(from), "{from} in {text}");
        let error = files::read::<Circuit>("c.json", &text.replacen(from, to, 1)).unwrap_err();
        assert!(error.to_string().contains(expected), "{error}");
    }
}
