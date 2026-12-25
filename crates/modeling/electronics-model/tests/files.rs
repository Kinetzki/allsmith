use allsmith_electronics_model::{
    files::DocumentFile,
    testing::{Sample, every_board_item, every_circuit_item},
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

    let text = round_trip(&every_board_item(&sample));
    let tracks = text.lines().filter(|line| line.contains("\"width\": 0.2, \"from\": ["));
    assert_eq!(tracks.count(), 2, "one line for each track:\n{text}");
    let empty = round_trip(&Board::new(BoardId::new(), "Empty", None));
    assert!(empty.contains("  \"areas\": [],\n"), "{empty}");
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
