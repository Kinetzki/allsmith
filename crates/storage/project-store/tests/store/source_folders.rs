//! Projects of other programs, whose files name further files.

use std::{fs, path::Path};

use allsmith_project_store::{ExportScope, MAX_FILE_BYTES, ProjectRepository, SourceFolder};

use crate::support::{Workspace, create_junction, describe};

/// A KiCad project next to the open one, with a secret beside it.
fn kicad_project(workspace: &Workspace) -> Box<dyn SourceFolder> {
    let folder = workspace.outer().join("mixer");
    fs::create_dir_all(folder.join("sheets/deep")).expect("creates");
    for (name, content) in [
        ("mixer.kicad_sch", "root"),
        ("sheets/power.kicad_sch", "power"),
        ("diode.lib", ".model D1 D"),
        ("../secret.txt", "secret"),
    ] {
        fs::write(folder.join(name), content).expect("writes");
    }
    workspace.open().open_folder_of(&folder.join("mixer.kicad_sch"), ExportScope::Anywhere).expect("opens")
}

#[test]
fn files_are_read_by_the_paths_that_another_file_gives() {
    let workspace = Workspace::new();
    let folder = kicad_project(&workspace);
    let read = |path: &str| folder.read(path).expect(path).map(|bytes| String::from_utf8(bytes).expect("text"));
    assert_eq!(read("mixer.kicad_sch").as_deref(), Some("root"));
    assert_eq!(read("sheets/power.kicad_sch").as_deref(), Some("power"));
    assert_eq!(read("sheets/deep/../power.kicad_sch").as_deref(), Some("power"));
    assert_eq!(read("sheets/missing.kicad_sch"), None);
    assert_eq!(read("missing/power.kicad_sch"), None);
}

/// Schematics name their simulation models by paths, too.
#[test]
fn t_store_21_a_model_file_beside_the_schematic_is_read_up_to_its_limit() {
    const LIMIT: u64 = 2 * 1024 * 1024;
    let workspace = Workspace::new();
    let folder = kicad_project(&workspace);
    for path in ["diode.lib", "./diode.lib", "sheets/../diode.lib", "DIODE.LIB"] {
        assert_eq!(folder.read_at_most(path, LIMIT).expect(path), b".model D1 D", "{path}");
    }
    let big = fs::File::create(workspace.outer().join("mixer/big.lib")).expect("creates");
    big.set_len(LIMIT).expect("grows");
    assert_eq!(folder.read_at_most("big.lib", LIMIT).expect("fits").len() as u64, LIMIT);
    big.set_len(LIMIT + 1).expect("grows");
    let refused = |path: &str| describe(&folder.read_at_most(path, LIMIT).expect_err(path));
    assert_eq!(refused("big.lib"), ("TooLarge", "big.lib".to_owned()));
    assert_eq!(refused("gone.lib"), ("Io", "gone.lib".to_owned()));
}

#[test]
fn t_tools_12_t_store_21_nothing_outside_the_folder_is_read() {
    let workspace = Workspace::new();
    let folder = kicad_project(&workspace);
    let secret = workspace.outer().join("secret.txt");
    let absolute = secret.to_str().expect("text");
    create_junction(&workspace.outer().join("mixer/link"), workspace.outer());
    for path in ["../secret.txt", absolute, "link/secret.txt", r"\\localhost\C$\secret.txt", r"\\.\pipe\x", "NUL", ""] {
        assert!(folder.read(path).is_ok_and(|content| content.is_none()), "{path}");
        assert!(folder.read_at_most(path, MAX_FILE_BYTES).is_err(), "{path}");
    }
    let refused = folder.read_at_most("../secret.txt", MAX_FILE_BYTES).expect_err("outside");
    assert_eq!(describe(&refused).0, "OutsideProject");
}

#[test]
fn t_tools_12_an_agent_opens_only_what_lies_in_the_project() {
    let workspace = Workspace::new();
    drop(kicad_project(&workspace));
    let repository = workspace.open();
    let outside = workspace.outer().join("mixer/mixer.kicad_sch");
    for path in [Path::new("../mixer/mixer.kicad_sch"), &outside, Path::new(r"\\localhost\C$\mixer.kicad_sch")] {
        let refused = repository.open_folder_of(path, ExportScope::ProjectOnly).err().expect("outside");
        assert_eq!(describe(&refused).0, "OutsideProject", "{path:?}");
    }
    workspace.write("kicad/mixer.kicad_sch", "inside");
    let folder =
        repository.open_folder_of(Path::new("kicad/mixer.kicad_sch"), ExportScope::ProjectOnly).expect("opens");
    assert_eq!(folder.read("mixer.kicad_sch").expect("reads").as_deref(), Some(&b"inside"[..]));
    assert_eq!(folder.read("../project.json").expect("stays inside"), None);
}

#[test]
fn t_store_09_a_file_over_the_limit_is_refused() {
    let workspace = Workspace::new();
    let folder = kicad_project(&workspace);
    let big = fs::File::create(workspace.outer().join("mixer/big.kicad_sch")).expect("creates");
    big.set_len(MAX_FILE_BYTES + 1).expect("grows");
    let error = folder.read("big.kicad_sch").expect_err("too large");
    assert_eq!(describe(&error), ("TooLarge", "big.kicad_sch".to_owned()));
}
