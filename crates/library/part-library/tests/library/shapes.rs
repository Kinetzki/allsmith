//! T-LIB-05: 3D shapes from KiCad's folder, and from nowhere else.

use std::{
    fs::{self, File},
    path::{Path, PathBuf},
};

use allsmith_kicad_format::{Source, read_footprint};
use allsmith_part_library::{KicadShapes, ShapeError};
use tempfile::TempDir;

/// Folders of programs for one user and for all, in which several versions of KiCad can be installed.
struct Computer {
    folder: TempDir,
}

impl Computer {
    fn new() -> Self {
        Self { folder: tempfile::tempdir().unwrap() }
    }

    fn path(&self, path: &str) -> PathBuf {
        self.folder.path().join(path)
    }

    fn write(&self, path: &str, contents: &str) {
        fs::create_dir_all(self.path(path).parent().unwrap()).unwrap();
        fs::write(self.path(path), contents).unwrap();
    }

    fn shapes(&self) -> KicadShapes {
        KicadShapes::installed_in(vec![self.path("own"), self.path("all")])
    }
}

const SHAPES: &str = "own/KiCad/10.0/share/kicad/3dmodels";

/// One version with a few shapes.
fn computer() -> Computer {
    let computer = Computer::new();
    for file in ["Pack.3dshapes/A.step", "Pack.3dshapes/A.wrl", "Pack.3dshapes/B.stp", "Pack.3dshapes/C 1,5mm.STEP"] {
        computer.write(&format!("{SHAPES}/{file}"), file);
    }
    computer.write(&format!("{SHAPES}/Pack.3dshapes/Only.wrl"), "VRML");
    computer.write(&format!("{SHAPES}/Pack.3dshapes/Notes.txt"), "text");
    computer.write("secret.step", "secret");
    computer.write("own/KiCad/10.0/share/kicad/secret.step", "secret");
    computer
}

fn not_found(name: &str) -> Result<Vec<u8>, ShapeError> {
    Err(ShapeError::NotFound { name: name.to_owned() })
}

fn found(contents: &str) -> Result<Vec<u8>, ShapeError> {
    Ok(contents.as_bytes().to_vec())
}

#[test]
fn t_lib_05_a_shape_is_found_by_the_name_that_a_footprint_has_for_it() {
    let computer = computer();
    let given = KicadShapes::from_folder(computer.path(SHAPES));
    let cases = [
        ("${KICAD10_3DMODEL_DIR}/Pack.3dshapes/A.step", "Pack.3dshapes/A.step"),
        ("${KICAD8_3DMODEL_DIR}/Pack.3dshapes/A.wrl", "Pack.3dshapes/A.step"),
        ("${KISYS3DMOD}/Pack.3dshapes/B.wrl", "Pack.3dshapes/B.stp"),
        ("${KICAD6_3DMODEL_DIR}/Pack.3dshapes\\\\B.stp", "Pack.3dshapes/B.stp"),
        ("Pack.3dshapes/C 1,5mm.step", "Pack.3dshapes/C 1,5mm.STEP"),
    ];
    for (path, expected) in cases {
        let text = format!("(footprint \"F\" (version 20260206) (generator \"test\") (model \"{path}\"))");
        let footprint = read_footprint(Source { file: "F.kicad_mod", text: &text }).unwrap().item.part;
        let [model] = &footprint.models[..] else { panic!("{path}: {:?}", footprint.models) };
        for shapes in [&computer.shapes(), &given] {
            assert_eq!(shapes.step(&model.file), found(expected), "{path}");
        }
    }
}

#[test]
fn t_lib_05_without_kicad_or_the_shape_nothing_is_found() {
    let computer = computer();
    for name in
        ["Pack.3dshapes/D.step", "Other.3dshapes/A.step", "Pack.3dshapes/Only.wrl", "Pack.3dshapes/A.step/B.step"]
    {
        assert_eq!(computer.shapes().step(name), not_found(name));
    }
    let nowhere = [
        KicadShapes::installed_in(Vec::new()),
        KicadShapes::installed_in(vec![computer.path("all")]),
        KicadShapes::from_folder(computer.path("own/KiCad/9.0")),
        KicadShapes::from_folder(computer.path(SHAPES).join("Pack.3dshapes/A.step")),
    ];
    for shapes in nowhere {
        assert_eq!(shapes.step("Pack.3dshapes/A.step"), Err(ShapeError::NoFolder), "{shapes:?}");
    }
    // KiCad can be installed while the program runs.
    let shapes = KicadShapes::installed_in(vec![computer.path("all")]);
    assert_eq!(shapes.step("Pack.3dshapes/A.step"), Err(ShapeError::NoFolder));
    computer.write("all/KiCad/9.0/share/kicad/3dmodels/Pack.3dshapes/A.step", "later");
    assert_eq!(shapes.step("Pack.3dshapes/A.step"), found("later"));
}

#[test]
fn t_lib_05_no_name_leads_out_of_the_folder() {
    let computer = computer();
    let outside = computer.path("secret.step");
    let outside = outside.to_str().unwrap();
    let (drive, path) = outside.split_at(2);
    assert!(Path::new(outside).is_file() && drive.ends_with(':'), "{outside}");
    let names = [
        "../secret.step".to_owned(),
        "..\\secret.step".to_owned(),
        "Pack.3dshapes/../../secret.step".to_owned(),
        "Pack.3dshapes/.. /../secret.step".to_owned(),
        "Pack.3dshapes/../Pack.3dshapes/A.step".to_owned(),
        outside.to_owned(),
        outside.replace('\\', "/"),
        path.to_owned(),
        format!("{drive}secret.step"),
        format!("\\\\?\\{outside}"),
        format!("\\\\localhost\\{}${path}", &drive[..1]),
        "/Pack.3dshapes/A.step".to_owned(),
        "Pack.3dshapes//A.step".to_owned(),
        "Pack.3dshapes/./A.step".to_owned(),
        "Pack.3dshapes/A.step.".to_owned(),
        "Pack.3dshapes/A.step ".to_owned(),
        "Pack.3dshapes/A.step:hidden".to_owned(),
        "Pack.3dshapes/?.step".to_owned(),
        "Pack.3dshapes/Notes.txt".to_owned(),
        "Pack.3dshapes/NUL.step".to_owned(),
        "NUL".to_owned(),
        "Pack.3dshapes/A".to_owned(),
        "Pack.3dshapes".to_owned(),
        "Pack.3dshapes/\0.step".to_owned(),
        String::new(),
    ];
    for name in names {
        assert_eq!(computer.shapes().step(&name), not_found(&name));
    }
}

#[cfg(windows)]
#[test]
fn t_lib_05_links_that_lead_out_of_the_folder_are_not_followed() {
    let computer = computer();
    computer.write("elsewhere/A.step", "secret");
    let link = |name: &str, target: &str| {
        let output = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .args(
                [format!("{SHAPES}/{name}"), target.to_owned()]
                    .map(|path| computer.path(&path).components().collect::<PathBuf>()),
            )
            .output()
            .unwrap();
        assert!(output.status.success(), "mklink: {}", String::from_utf8_lossy(&output.stderr));
    };
    link("Out.3dshapes", "elsewhere");
    link("In.3dshapes", &format!("{SHAPES}/Pack.3dshapes"));
    assert_eq!(computer.shapes().step("Out.3dshapes/A.step"), not_found("Out.3dshapes/A.step"));
    assert_eq!(computer.shapes().step("In.3dshapes/A.step"), found("Pack.3dshapes/A.step"));
}

#[test]
fn t_lib_05_the_newest_version_comes_first() {
    let computer = Computer::new();
    let installed = [
        ("all/KiCad/8.0", "8", &["Old", "Both", "All"][..]),
        ("own/KiCad/9.0", "9", &["Both", "All"]),
        ("all/KiCad/10.0", "10", &["All"]),
        // Neither is a version of KiCad.
        ("own/KiCad/99.x", "none", &["None", "All"]),
        ("own/KiCad", "none", &["None", "All"]),
    ];
    for (folder, version, names) in installed {
        for name in names {
            computer.write(&format!("{folder}/share/kicad/3dmodels/Pack.3dshapes/{name}.step"), version);
        }
    }
    // KiCad can be installed without 3D shapes.
    computer.write("own/KiCad/11.0/bin/kicad.exe", "");
    for (name, version) in [("All", "10"), ("Both", "9"), ("Old", "8")] {
        assert_eq!(computer.shapes().step(&format!("Pack.3dshapes/{name}.step")), found(version), "{name}");
    }
    assert_eq!(computer.shapes().step("Pack.3dshapes/None.step"), not_found("Pack.3dshapes/None.step"));
}

#[test]
fn t_lib_05_a_file_can_have_200_megabytes() {
    let computer = computer();
    let file = File::options().write(true).open(computer.path(SHAPES).join("Pack.3dshapes/A.step")).unwrap();
    let limit = 200 * 1024 * 1024;
    file.set_len(limit + 1).unwrap();
    let (name, reason) = ("Pack.3dshapes/A.step".to_owned(), "it is over 200 MB".to_owned());
    assert_eq!(computer.shapes().step(&name), Err(ShapeError::Unreadable { name: name.clone(), reason }));
    file.set_len(limit).unwrap();
    assert_eq!(computer.shapes().step(&name).map(|file| file.len() as u64), Ok(limit));
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_lib_05_shapes_come_from_the_kicad_that_is_installed_here() {
    let resistor = KicadShapes::installed().step("Resistor_SMD.3dshapes/R_0603_1608Metric.wrl");
    let resistor = resistor.expect("this test reads a 3D shape of KiCad, which has to be installed");
    assert!(resistor.starts_with(b"ISO-10303-21;"));
}
