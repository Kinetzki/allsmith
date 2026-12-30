//! The code maps of the designs: where everything lives.

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

const DESIGNS: [&str; 5] = [
    "docs/design/cad-foundation.md",
    "docs/design/pcb-foundation.md",
    "docs/design/circuit-simulation.md",
    "docs/design/exploded-view.md",
    "docs/design/board-3d-view.md",
];
/// They are still being built, so their maps also name places that do not exist yet.
const BEGUN: [&str; 2] = ["docs/design/part-shapes.md", "docs/design/more-tools.md"];
const FEATURES: &str = "apps/desktop/src/features";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The places in the code that stand in the chapter about the architecture, between backticks.
fn places(design: &str) -> BTreeSet<String> {
    let chapter = design.split("\n## ").find(|chapter| chapter.starts_with("3. Architecture"));
    let quoted = chapter.expect("chapter 3 is the architecture").split('`').skip(1).step_by(2);
    quoted.filter(|text| text.starts_with("crates/") || text.starts_with("apps/")).map(str::to_owned).collect()
}

fn folders(path: &str) -> impl Iterator<Item = String> {
    let entries = fs::read_dir(root().join(path)).expect("the folder can be read");
    let entries = entries.map(|entry| entry.expect("the folder can be read"));
    let path = path.to_owned();
    entries
        .filter(|entry| entry.path().is_dir())
        .map(move |entry| format!("{path}/{}", entry.file_name().to_string_lossy()))
}

#[test]
fn t_arch_05_t_arch_10_the_code_maps_name_every_crate_and_feature_where_it_is() {
    let read = |design: &str| places(&fs::read_to_string(root().join(design)).expect("the design can be read"));
    let mut mapped: BTreeSet<String> = DESIGNS.into_iter().flat_map(read).collect();
    let gone: Vec<_> = mapped.iter().filter(|place| !root().join(place).exists()).collect();
    assert!(gone.is_empty(), "the designs name places that do not exist: {gone:?}");

    mapped.extend(BEGUN.into_iter().flat_map(read));
    let crates = folders("crates").flat_map(|group| folders(&group).collect::<Vec<_>>());
    let all: BTreeSet<String> = crates.chain(folders(FEATURES)).collect();
    assert!(all.len() > 50, "only {} crates and features were found", all.len());
    let missing: Vec<_> = all.difference(&mapped).collect();
    assert!(missing.is_empty(), "no code map says what these are for: {missing:?}");
}
