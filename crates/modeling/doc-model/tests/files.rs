mod common;

use allsmith_doc_model::{
    Command, DocError, FeatureId, Part, PartId, Project, SCHEMA_VERSION, apply,
    files::{ProjectFiles, from_files, from_mixed_files, to_files},
};
use common::*;
use uuid::Uuid;

#[test]
fn t_doc_01_projects_round_trip_byte_for_byte() {
    for project in [Project::new("Empty"), full_project()] {
        let files = to_files(&project);
        let loaded = from_files(&files).unwrap();
        assert_eq!(loaded, project);
        assert_eq!(to_files(&loaded), files);
    }
}

#[test]
fn t_doc_01_every_document_has_its_own_file() {
    let names: Vec<String> = to_files(&full_project()).into_keys().collect();
    let expected = [
        format!("assemblies/{ASSEMBLY}.json"),
        format!("drawings/{DRAWING}.json"),
        format!("parts/{PART}.json"),
        "project.json".to_owned(),
    ];
    assert_eq!(names, expected);
}

/// Replaces text in one file and loads the result.
fn load_with(file: &str, from: &str, to: &str) -> Result<Project, DocError> {
    let mut files = to_files(&full_project());
    let text = files.get_mut(file).unwrap();
    assert!(text.contains(from), "{file} does not contain {from}");
    *text = text.replacen(from, to, 1);
    from_files(&files)
}

#[test]
fn t_doc_02_newer_versions_are_refused_even_with_unknown_fields() {
    let newer = SCHEMA_VERSION + 1;
    let result = load_with("project.json", "\"schema_version\": 1,", "\"schema_version\": 2, \"materials\": [],");
    assert_eq!(result, Err(DocError::UnsupportedSchemaVersion { found: newer, supported: SCHEMA_VERSION }));
}

#[test]
fn t_doc_02_older_versions_are_upgraded() {
    let project = load_with("project.json", "\"schema_version\": 1", "\"schema_version\": 0").unwrap();
    assert_eq!(project, full_project());
    assert!(to_files(&project)["project.json"].contains("\"schema_version\": 1"));
}

#[test]
fn t_doc_03_damaged_files_are_named() {
    let part = format!("parts/{PART}.json");
    let assembly = format!("assemblies/{ASSEMBLY}.json");
    let drawing = format!("drawings/{DRAWING}.json");
    let sketch_id = format!("\"id\": \"{}\",", feature_id(SKETCH));
    let point_id = format!("\"id\": \"{}\",", entity_id(11));
    let joint_id = format!("\"id\": \"{}\",", Uuid::from_u128(0x2201));
    let view_id = format!("\"id\": \"{}\",", Uuid::from_u128(0x3101));
    let part_id = PART.to_string();
    let parent = format!("\"parent\": \"{}\"", Uuid::from_u128(0x3101));
    let cases: Vec<(&str, &str, &str, String)> = vec![
        ("bad json", "project.json", "{", "".into()),
        ("bad json", &part, "\"name\"", "name".into()),
        ("missing name", &part, "\"name\": \"Gehäuse\",", "".into()),
        ("empty name", &part, "Gehäuse", "  ".into()),
        ("unknown field", &part, "\"name\": \"Gehäuse\",", "\"name\": \"G\", \"extra\": 1,".into()),
        ("missing feature id", &part, &sketch_id, "".into()),
        ("missing entity id", &part, &point_id, "".into()),
        ("missing joint id", &assembly, &joint_id, "".into()),
        ("missing view id", &drawing, &view_id, "".into()),
        ("duplicate feature id", &part, &sketch_id, format!("\"id\": \"{}\",", feature_id(2))),
        ("duplicate entity id", &part, &point_id, format!("\"id\": \"{}\",", entity_id(12))),
        ("other id than the file name", &part, &part_id, FeatureId::new().to_string()),
        ("value out of range", &part, "\"distance\": 10.5", "\"distance\": -10.5".into()),
        ("huge value", &part, "\"distance\": 10.5", "\"distance\": 1e999".into()),
        ("unsafe import name", &part, "ab12.step", "../ab12.step".into()),
        ("missing point", &part, "\"start\": \"0", "\"start\": \"f".into()),
        ("view of itself", &drawing, &parent, format!("\"parent\": \"{}\"", Uuid::from_u128(0x3103))),
    ];
    for (case, file, from, to) in cases {
        match load_with(file, from, &to) {
            Err(DocError::CorruptFile { file: named, reason }) => {
                assert_eq!(named, file, "{case}");
                assert!(!reason.is_empty(), "{case}");
            }
            other => panic!("{case}: {other:?}"),
        }
    }
}

#[test]
fn t_doc_03_a_reference_to_a_later_feature_is_damage() {
    let mut project = full_project();
    project.parts[0].features.swap(0, 2);
    let error = from_files(&to_files(&project)).unwrap_err();
    let DocError::CorruptFile { file, reason } = error else { panic!("{error:?}") };
    assert_eq!(file, format!("parts/{PART}.json"));
    assert!(reason.contains("features[0].kind.sketch") && reason.contains("earlier"), "{reason}");
}

#[test]
fn t_doc_03_missing_and_unlisted_files_are_named() {
    let part = format!("parts/{PART}.json");
    let without = |name: &str| {
        let mut files = to_files(&full_project());
        files.remove(name);
        files
    };
    let named = |files: &ProjectFiles| match from_files(files) {
        Err(DocError::CorruptFile { file, .. }) => file,
        other => panic!("{other:?}"),
    };
    assert_eq!(named(&without("project.json")), "project.json");
    assert_eq!(named(&without(&part)), part);
    let mut extra = to_files(&full_project());
    extra.insert("parts/stray.json".into(), "{}".into());
    assert_eq!(named(&extra), "parts/stray.json");
    let mut twice = to_files(&full_project());
    let listed = format!("\"{PART}\"");
    let index = twice["project.json"].replacen(&listed, &format!("{listed}, {listed}"), 1);
    twice.insert("project.json".into(), index);
    assert_eq!(named(&twice), "project.json");
}

#[test]
fn t_doc_08_files_from_two_versions_make_a_project_of_every_document_that_is_there() {
    let part = |number: u128, name: &str| Part {
        id: PartId(Uuid::from_u128(number)),
        name: name.to_owned(),
        features: vec![],
    };
    let with = |parts: &[(u128, &str)]| {
        let mut project = full_project();
        project.parts.extend(parts.iter().map(|(number, name)| part(*number, name)));
        to_files(&project)
    };
    let mine = with(&[(9, "Mine"), (3, "Changed by me"), (5, "Deleted elsewhere")]);
    let theirs = with(&[(3, "Changed elsewhere"), (4, "Added elsewhere")]);
    let mut mixed = theirs.clone();
    mixed.insert("project.json".to_owned(), mine["project.json"].clone());
    for number in [9, 3] {
        let path = format!("parts/{}.json", Uuid::from_u128(number));
        mixed.insert(path.clone(), mine[&path].clone());
    }

    from_files(&mixed).expect_err("the list and the files do not match");
    let project = from_mixed_files(&mixed).unwrap();
    let names: Vec<&str> = project.parts.iter().map(|part| part.name.as_str()).collect();
    assert_eq!(names[1..], ["Mine", "Changed by me", "Added elsewhere"]);
    assert_eq!((project.assemblies, project.drawings), (full_project().assemblies, full_project().drawings));

    for files in [mine, theirs] {
        assert_eq!(from_mixed_files(&files), from_files(&files), "files of one version are read as usual");
    }
}

#[test]
fn references_broken_by_a_delete_still_load() {
    let project = full_project();
    let part = PART;
    for id in 1..=15 {
        let deleted = apply(&project, &Command::DeleteFeature { part, feature: feature_id(id) }).unwrap();
        assert_eq!(from_files(&to_files(&deleted)).unwrap(), deleted, "feature {id}");
    }
    let without_part = apply(&project, &Command::DeletePart { part }).unwrap();
    assert_eq!(from_files(&to_files(&without_part)).unwrap(), without_part);
    let without_assembly = apply(&project, &Command::DeleteAssembly { assembly: ASSEMBLY }).unwrap();
    assert_eq!(from_files(&to_files(&without_assembly)).unwrap(), without_assembly);
}
