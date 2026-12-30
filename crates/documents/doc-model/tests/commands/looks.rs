//! The colour of a part and what it is made of.

use std::{collections::BTreeSet, fs, path::Path};

use allsmith_doc_model::*;
use serde_json::json;

use crate::common::*;

const RED: Color = Color([0xd9, 0x3a, 0x05]);

fn looking(project: &Project, color: Option<Color>, material: Option<Material>) -> Result<Project, DocError> {
    apply(project, &Command::SetPartLook { part: PART, color, material })
}

fn material(name: &str, density: f64) -> Option<Material> {
    Some(Material { name: name.into(), density })
}

#[test]
fn t_doc_51_a_part_gets_a_color_and_a_material_and_loses_them_again() {
    let before = full_project();
    let file = format!("parts/{PART}.json");
    let after = looking(&before, Some(RED), material(" Steel ", 7850.0)).unwrap();
    let part = after.part(PART).unwrap();
    assert_eq!((part.color, part.material.clone()), (Some(RED), material("Steel", 7850.0)));

    let written = files::to_files(&after);
    assert!(written[&file].contains("\"color\": \"#d93a05\""), "{}", written[&file]);
    assert_eq!(files::from_files(&written).unwrap(), after);

    let copy = Command::DuplicatePart { part: PART, id: PartId::new(), name: String::new() };
    let copied = &apply(&after, &copy).unwrap().parts[1];
    assert_eq!((copied.color, &copied.material), (part.color, &part.material));

    let only_color = looking(&after, Some(RED), None).unwrap();
    assert_eq!((only_color.parts[0].color, &only_color.parts[0].material), (Some(RED), &None));
    let neither = looking(&after, None, None).unwrap();
    assert_eq!(neither, before);
    assert_eq!(files::to_files(&neither), files::to_files(&before));
}

#[test]
fn t_doc_51_impossible_looks_are_refused() {
    let project = full_project();
    let too_long = "x".repeat(limits::MAX_NAME_CHARS + 1);
    let cases = [
        (material("", 1000.0), "material.name"),
        (material(" ", 1000.0), "material.name"),
        (material(&too_long, 1000.0), "material.name"),
        (material("Steel", 0.0), "material.density"),
        (material("Steel", -7850.0), "material.density"),
        (material("Steel", 25_001.0), "material.density"),
        (material("Steel", f64::INFINITY), "material.density"),
        (material("Steel", f64::NAN), "material.density"),
    ];
    for (material, expected) in cases {
        let refused = looking(&project, None, material.clone());
        assert!(
            matches!(&refused, Err(DocError::InvalidArgs { field, .. }) if field == expected),
            "{material:?}: {refused:?}"
        );
    }
    let nobody = Command::SetPartLook { part: PartId::new(), color: None, material: None };
    assert!(matches!(apply(&project, &nobody), Err(DocError::NotFound { .. })));

    let written = files::to_files(&looking(&project, Some(RED), material("Steel", 7850.0)).unwrap());
    let file = format!("parts/{PART}.json");
    for (from, to) in [("7850.0", "0.0"), ("\"Steel\"", "\"\""), ("#d93a05", "#d93a0g")] {
        let mut broken = written.clone();
        broken.insert(file.clone(), written[&file].replacen(from, to, 1));
        assert_ne!(broken, written, "{from} is not in the file");
        assert!(files::from_files(&broken).is_err(), "{to} was read");
    }
}

#[test]
fn t_doc_51_colors_are_written_like_1e90ff() {
    let read = |color: &str| {
        serde_json::from_value::<Command>(json!({ "type": "set_part_look", "part": PART, "color": color }))
    };
    let expected = Command::SetPartLook { part: PART, color: Some(Color([0x1e, 0x90, 0xff])), material: None };
    for right in ["#1e90ff", "#1E90FF"] {
        assert_eq!(read(right).unwrap(), expected, "{right}");
    }
    assert_eq!(serde_json::to_value(Color([0, 0x90, 0x0f])).unwrap(), json!("#00900f"));
    for wrong in ["#12345g", "1e90ff", "#1e90f", "#1e90ff0", "#+e90ff", "#1e90fé", "#", "", "red"] {
        let error = read(wrong).unwrap_err().to_string();
        assert!(error.contains("write it like #1e90ff"), "{wrong}: {error}");
    }
}

/// The window's list of materials takes them from this file.
#[test]
fn t_doc_51_the_materials_to_choose_from_are_exported_to_the_window() {
    let all = || {
        MATERIALS.iter().flat_map(|(group, listed)| listed.iter().map(move |(name, density)| (group, name, *density)))
    };
    let names: BTreeSet<String> = all().map(|(_, name, _)| name.to_lowercase()).collect();
    assert_eq!(names.len(), all().count(), "a name stands there twice");
    for (_, name, density) in all() {
        let listed = Material::listed(&format!(" {} ", name.to_uppercase()));
        assert_eq!(listed, material(name, density));
        looking(&full_project(), None, listed).unwrap();
    }
    assert_eq!(Material::listed("Unobtainium"), None);

    let line = |(group, name, density): (&&str, &&str, f64)| {
        format!("  {}", json!({ "group": group, "name": name, "density": density }))
    };
    let content = format!("[\n{}\n]\n", all().map(line).collect::<Vec<_>>().join(",\n"));
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../apps/desktop/src/generated");
    let file = folder.join("materials.json");
    if fs::read_to_string(&file).ok().as_ref() != Some(&content) {
        fs::create_dir_all(&folder)
            .and_then(|()| fs::write(&file, content))
            .expect("the generated files can be written");
    }
}
