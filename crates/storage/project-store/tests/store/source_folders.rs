//! Projects of other programs, whose files name further files.

use std::{fs, path::Path};

use allsmith_project_store::{ExportScope, MAX_FILE_BYTES, ProjectRepository, SourceFolder};

use crate::support::{Workspace, create_junction, describe};

/// A KiCad project next to the open one, with a secret beside it.
fn kicad_project(workspace: &Workspace) -> Box<dyn SourceFolder> {
    let folder = workspace.outer().join("mixer");
    fs::create_dir_all(folder.join("sheets/deep")).expect("creates");
    for (name, content) in
        [("mixer.kicad_sch", "root"), ("sheets/power.kicad_sch", "power"), ("../secret.txt", "secret")]
    {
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

#[test]
fn t_tools_12_nothing_outside_the_folder_is_read() {
    let workspace = Workspace::new();
    let folder = kicad_project(&workspace);
    let secret = workspace.outer().join("secret.txt");
    let absolute = secret.to_str().expect("text");
    create_junction(&workspace.outer().join("mixer/link"), workspace.outer());
    for path in ["../secret.txt", absolute, "link/secret.txt", r"\\localhost\C$\secret.txt", r"\\.\pipe\x", "NUL", ""] {
        assert!(folder.read(path).is_ok_and(|content| content.is_none()), "{path}");
    }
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
