//! What comes out of files with simulation models. All samples are made up here, because the makers' licences forbid
//! passing theirs on.

mod again;
mod dangerous;
mod ground;
mod hostile;
mod kinds;
mod left_out;
mod lines;
mod notes;
mod refused;
mod shorthand;
mod simulated;
mod together;
mod values;
mod words;

use allsmith_model_reader::{Model, ModelFile, Refused, read, read_again};

/// Whatever comes out has to come out unchanged when it is read again (T-READER-02).
fn read_file(file: impl AsRef<[u8]>) -> ModelFile {
    let found = read(file.as_ref()).unwrap();
    for model in &found.models {
        let again = read_again(&model.name, &model.lines).unwrap_or_else(|refused| panic!("{refused}\n{model:#?}"));
        assert_eq!(again, Model { is_used_by_others: false, notes: Vec::new(), ..model.clone() });
    }
    found
}

/// The first model of a file in which nothing is refused.
fn model(file: &str) -> Model {
    let found = read_file(file);
    assert_eq!(found.refused, []);
    found.models.into_iter().next().unwrap()
}

/// The text of the first model without its `.subckt` and its `.ends`.
fn inside(file: &str) -> Vec<String> {
    let lines = model(file).lines;
    let end = lines.iter().position(|line| line.starts_with(".ends")).unwrap();
    lines[1..end].to_vec()
}

/// What becomes of the line of an element in a part with the pins `a` and `b`.
fn element(line: &str) -> String {
    inside(&format!(".subckt x a b\n{line}\n.ends")).remove(0)
}

/// The only refusal in a file.
fn refusal(file: &str) -> Refused {
    let mut refused = read_file(file).refused;
    assert_eq!(refused.len(), 1, "{refused:#?}");
    refused.remove(0)
}

/// Why a part with the pins `a` and `b` and these lines cannot be used.
fn reason(lines: &str) -> String {
    refusal(&format!(".subckt x a b\n{lines}\n.ends")).reason
}

fn names(models: &[Model]) -> Vec<&str> {
    models.iter().map(|model| &*model.name).collect()
}
