use std::sync::Arc;

use allsmith_doc_model::{
    Command, DocError, DrawingView, FeatureId, ModelRef, Part, PartId, Project, SCHEMA_VERSION, SimulationModelId,
    ViewDirection, ViewKind, apply,
    files::{ProjectFiles, from_files, from_mixed_files, to_files},
};
use allsmith_electronics_model::{
    Behavior, ModelText, SimulationModel,
    check::{BrokenLink, LinkOwner, broken_board_links, broken_circuit_links},
};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::common::*;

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
    let (from, to) = (version(SCHEMA_VERSION), version(newer) + ", \"materials\": []");
    let result = load_with("project.json", &from, &to);
    assert_eq!(result, Err(DocError::UnsupportedSchemaVersion { found: newer, supported: SCHEMA_VERSION }));
}

fn version(number: u32) -> String {
    format!("\"schema_version\": {number}")
}

#[test]
fn t_doc_02_older_versions_are_upgraded() {
    let project = load_with("project.json", &version(SCHEMA_VERSION), &version(0)).unwrap();
    assert_eq!(project, full_project());
    assert!(to_files(&project)["project.json"].contains(&version(SCHEMA_VERSION)));
}

/// Files as version 0.1.0 wrote them: the same documents, and a list without the kinds that came later.
fn files_of_version_1(project: &Project) -> ProjectFiles {
    let mut files = to_files(project);
    let index = files["project.json"].replace(&version(SCHEMA_VERSION), &version(1));
    let (known, _) = index.split_once(",\n  \"circuits\"").unwrap();
    files.insert("project.json".into(), format!("{known}\n}}\n"));
    files
}

/// `version-1` was saved by the released 0.1.0, `version-2` with the files of 0.2.0, and `version-3` with those of
/// 0.3.0 before a view could be exploded.
pub fn saved(folder: &str) -> ProjectFiles {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(folder);
    let mut files = ProjectFiles::new();
    let mut folders = vec![String::new()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(root.join(&folder)).unwrap() {
            let entry = entry.unwrap();
            let path = folder.clone() + &entry.file_name().into_string().unwrap();
            if entry.file_type().unwrap().is_dir() {
                folders.push(path + "/");
            } else {
                files.insert(path, std::fs::read_to_string(entry.path()).unwrap().replace("\r\n", "\n"));
            }
        }
    }
    files
}

#[test]
fn t_doc_09_t_doc_20_projects_of_version_0_1_0_open_unchanged() {
    let saved = saved("version-1");
    assert!(saved["project.json"].contains(&version(1)));
    let cases = [saved, files_of_version_1(&full_project()), files_of_version_1(&Project::new("Empty"))];
    for files in cases {
        let project = from_files(&files).unwrap();
        assert!(project.circuits.is_empty() && project.boards.is_empty());
        assert!(project.symbols.is_empty() && project.footprints.is_empty() && project.simulation_models.is_empty());
        let mut again = to_files(&project);
        assert_eq!(files_of_version_1(&project), files, "nothing but the list of documents gets another text");
        assert_eq!(from_files(&again).unwrap(), project);
        again.remove("project.json");
        assert!(again.iter().all(|(path, text)| files[path] == *text));
    }
}

#[test]
fn t_doc_20_projects_of_version_0_2_0_open_without_models_and_test_setups() {
    let saved = saved("version-2");
    assert!(saved["project.json"].contains(&version(2)));
    let project = from_files(&saved).unwrap();
    let counts = [project.circuits.len(), project.boards.len(), project.symbols.len(), project.footprints.len()];
    assert_eq!((counts, project.simulation_models.len()), ([1, 1, 5, 2], 0));
    let circuit = &project.circuits[0];
    assert!(circuit.test_setups.is_empty() && circuit.components.iter().all(|part| part.simulation.is_none()));

    let again = to_files(&project);
    assert_eq!(from_files(&again).unwrap(), project);
    assert_eq!(again.keys().collect::<Vec<_>>(), saved.keys().collect::<Vec<_>>());
    for (path, text) in &again {
        let [new, old]: [Value; 2] = [text, &saved[path]].map(|text| serde_json::from_str(text).unwrap());
        assert_eq!(without_news(path, new), old, "{path}");
    }
}

/// What version 3 has brought into a file, as long as nobody has used it.
fn without_news(path: &str, mut document: Value) -> Value {
    let take = |document: &mut Value, field: &str, unused: Value| {
        assert_eq!(document.as_object_mut().unwrap().remove(field), Some(unused), "{path}: {field}");
    };
    if path == "project.json" {
        take(&mut document, "simulation_models", json!([]));
        document["schema_version"] = json!(2);
    } else if path.starts_with("circuits/") {
        take(&mut document, "test_setups", json!([]));
        for component in document["components"].as_array_mut().unwrap() {
            take(component, "simulation", Value::Null);
        }
    }
    document
}

/// Of each base view, whether it shows an assembly and how far that is exploded.
fn exploded_views(project: &Project) -> Vec<(bool, f64)> {
    let views = project.drawings.iter().flat_map(|drawing| &drawing.views);
    let base = views.filter_map(|view| match view.kind {
        ViewKind::Base { model, exploded, .. } => Some((matches!(model, ModelRef::Assembly(_)), exploded)),
        _ => None,
    });
    base.collect()
}

#[test]
fn t_doc_24_drawings_of_version_0_3_0_stay_the_same_to_the_letter() {
    let saved = saved("version-3");
    assert!(saved["project.json"].contains(&version(3)));
    let project = from_files(&saved).unwrap();
    assert_eq!(exploded_views(&project), [(false, 0.0), (true, 0.0), (true, 0.0)]);
    assert_eq!((project.drawings[0].views.len(), project.boards.len()), (6, 1));
    assert_eq!(to_files(&project), saved);
}

/// Changes a view of the sample to one of this model.
fn show(model: ModelRef, exploded: f64) -> (Project, Command) {
    let project = full_project();
    let kind = ViewKind::Base { model, direction: ViewDirection::Front, exploded };
    let view = DrawingView { kind, ..project.drawings[0].views[1].clone() };
    (project, Command::EditView { drawing: DRAWING, view })
}

#[test]
fn t_doc_25_how_far_an_assembly_is_exploded_is_kept_with_the_view() {
    let drawing = format!("drawings/{DRAWING}.json");
    for exploded in [0.4, 1.0, 0.0] {
        let (project, command) = show(ModelRef::Assembly(ASSEMBLY), exploded);
        let edited = apply(&project, &command).unwrap();
        assert_eq!(exploded_views(&edited), [(false, 0.0), (true, exploded)]);
        let files = to_files(&edited);
        assert_eq!(files[&drawing].contains("\"exploded\""), exploded != 0.0, "{exploded}");
        assert_eq!(from_files(&files).unwrap(), edited);
    }

    let (assembly, part) = (ModelRef::Assembly(ASSEMBLY), ModelRef::Part(PART));
    for (model, exploded) in [(assembly, -0.01), (assembly, 1.01), (assembly, f64::NAN), (part, 0.4)] {
        let (project, command) = show(model, exploded);
        let refused = apply(&project, &command).unwrap_err();
        assert!(
            matches!(&refused, DocError::InvalidArgs { field, .. } if field == "view.kind.exploded"),
            "{refused:?}"
        );
    }
    for (direction, exploded) in [("top", "-0.01"), ("top", "1.01"), ("front", "0.4")] {
        let direction = format!("\"direction\": \"{direction}\"");
        let refused = load_with(&drawing, &direction, &format!("{direction}, \"exploded\": {exploded}")).unwrap_err();
        let DocError::CorruptFile { file, reason } = &refused else { panic!("{refused:?}") };
        assert!(*file == drawing && reason.contains("kind.exploded"), "{refused}");
    }
}

#[test]
fn t_doc_21_t_doc_23_simulation_models_and_test_setups_round_trip() {
    let mut project = electronic_project();
    let from_file = project.simulation_models.last().unwrap();
    let Behavior::File(text) = &from_file.behavior else { panic!("{from_file:?}") };
    let generic = SimulationModel {
        id: SimulationModelId::new(),
        name: "Generic".into(),
        behavior: Behavior::Generic(ModelText {
            file: None,
            values: [("V_out".to_owned(), 3.3.try_into().unwrap())].into(),
            ..text.clone()
        }),
    };
    project.simulation_models.push(generic.into());
    let files = to_files(&project);
    let loaded = from_files(&files).unwrap();
    assert_eq!(loaded, project);
    assert_eq!(to_files(&loaded), files);
    assert_eq!(from_mixed_files(&files).unwrap(), project);
    let models: Vec<&String> = files.keys().filter(|path| path.starts_with("simulation-models/")).collect();
    let mut expected: Vec<String> = ids(&project).map(|id| format!("simulation-models/{id}.json")).collect();
    expected.sort();
    assert_eq!(models, expected.iter().collect::<Vec<_>>(), "one file each");
    assert_eq!(loaded.circuits[0].test_setups.len(), 6);
    assert_eq!(ids(&loaded).collect::<Vec<_>>(), ids(&project).collect::<Vec<_>>(), "in their order");
}

fn ids(project: &Project) -> impl Iterator<Item = SimulationModelId> {
    project.simulation_models.iter().map(|model| model.id)
}

#[test]
fn t_doc_22_a_component_whose_model_is_gone_is_kept_and_listed() {
    let mut project = electronic_project();
    project.simulation_models.clear();
    let read = from_files(&to_files(&project)).unwrap();
    assert_eq!(read, project);
    let broken = broken_circuit_links(&read.circuits[0], read.catalog());
    let [BrokenLink { of, reason }] = &broken[..] else { panic!("{broken:?}") };
    assert_eq!(*of, LinkOwner::Component(read.circuits[0].components[0].id));
    assert!(matches!(reason, DocError::NotFound { what: "simulation model", .. }), "{reason}");
}

#[test]
fn t_doc_10_circuits_boards_symbols_and_footprints_round_trip() {
    let project = electronic_project();
    let files = to_files(&project);
    let loaded = from_files(&files).unwrap();
    assert_eq!(loaded, project);
    assert_eq!(to_files(&loaded), files);
    let count = |folder: &str| files.keys().filter(|path| path.starts_with(folder)).count();
    assert_eq!([count("circuits/"), count("boards/")], [1, 1]);
    assert_eq!([count("symbols/"), count("footprints/")], [project.symbols.len(), project.footprints.len()]);
    assert_eq!(from_mixed_files(&files).unwrap(), project);
}

#[test]
fn a_project_file_that_is_not_an_object_is_damaged() {
    for text in ["[1]", "[1, \"Name\", \"millimeters\", [], [], []]", "3", "null"] {
        let files = ProjectFiles::from([("project.json".to_owned(), text.to_owned())]);
        assert!(matches!(from_files(&files), Err(DocError::CorruptFile { .. })), "{text}");
    }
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
fn t_doc_11_t_doc_22_damaged_circuits_boards_parts_and_models_are_named() {
    type Damage = fn(&mut Value);
    let cases: [(&str, &str, Damage); 18] = [
        ("no pages", "circuits/", |circuit| circuit["pages"] = json!([])),
        ("pin without a number", "circuits/", |circuit| {
            circuit["components"][0]["pins"][""] = json!({ "type": "unused" })
        }),
        ("unknown kind", "circuits/", |circuit| circuit["components"][0]["pins"]["1"] = json!({ "type": "wire" })),
        ("wire out of range", "circuits/", |circuit| circuit["pages"][1]["wires"][0]["to"] = json!([2500, 0])),
        ("component twice", "circuits/", |circuit| {
            circuit["components"][1]["id"] = circuit["components"][0]["id"].clone()
        }),
        ("unknown layer", "boards/", |board| board["tracks"][0]["layer"] = json!("F.Copper")),
        ("negative width", "boards/", |board| board["tracks"][0]["width"] = json!(-0.2)),
        ("via out of range", "boards/", |board| board["vias"][0]["at"] = json!([0, 1500])),
        ("track twice", "boards/", |board| board["tracks"][1]["id"] = board["tracks"][0]["id"].clone()),
        ("three layers", "boards/", |board| board["copper_layers"] = json!(3)),
        ("pin without a number", "symbols/", |symbol| symbol["units"][0]["pins"][0]["number"] = json!(" ")),
        ("missing number", "symbols/", |symbol| {
            drop(symbol["units"][0]["pins"][0].as_object_mut().unwrap().remove("number"))
        }),
        ("negative pad", "footprints/", |footprint| {
            footprint["pads"][0]["shape"] = json!({ "type": "circle", "diameter": -1 })
        }),
        ("unknown origin", "simulation-models/", |model| model["behavior"]["origin"] = json!("guess")),
        ("nothing that it does", "simulation-models/", |model| model["behavior"] = json!({ "origin": "file" })),
        ("no name", "simulation-models/", |model| model["name"] = json!("")),
        ("pin of a model without a number", "circuits/", |circuit| {
            circuit["components"][0]["simulation"]["copies"][0]["1"] = json!("")
        }),
        ("measurement without a name", "circuits/", |circuit| {
            circuit["test_setups"][0]["setup"]["measurements"][0]["name"] = json!(" ")
        }),
    ];
    let whole = to_files(&electronic_project());
    for (case, folder, damage) in cases {
        let mut files = whole.clone();
        let (path, text) = files.iter_mut().find(|(path, _)| path.starts_with(folder)).unwrap();
        let path = path.clone();
        let mut document = serde_json::from_str(text).unwrap();
        damage(&mut document);
        *text = document.to_string();
        match from_files(&files) {
            Err(DocError::CorruptFile { file, reason }) => {
                assert!(file == path && !reason.is_empty(), "{case}: {file}")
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
        left_out_of_export: false,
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
fn t_doc_12_a_reference_that_leads_nowhere_is_kept_and_listed() {
    let mut project = electronic_project();
    let (r1, circuit) = (project.circuits[0].components[0].id, project.circuits[0].id);
    let board = project.boards[0].clone();
    let loose: Vec<_> = board.loose.iter().map(|loose| LinkOwner::Loose(loose.id)).collect();
    assert!(!loose.is_empty() && !board.placements.is_empty());

    project.footprints.clear();
    let read = |project: &Project| {
        let read = from_files(&to_files(project)).unwrap();
        assert_eq!(read, *project);
        read
    };
    let owners = |broken: Vec<BrokenLink>| broken.into_iter().map(|link| link.of).collect::<Vec<_>>();
    let on_board = |project: &Project| {
        let circuit = project.circuit_of(&project.boards[0]).map(AsRef::as_ref);
        owners(broken_board_links(&project.boards[0], circuit, project.catalog()))
    };
    let without_footprints = read(&project);
    assert_eq!(on_board(&without_footprints), loose);
    let broken = broken_circuit_links(&without_footprints.circuits[0], without_footprints.catalog());
    assert!(broken.iter().any(|link| link.of == LinkOwner::Component(r1)));
    assert!(
        broken.iter().all(|link| matches!(link.reason, DocError::NotFound { what: "footprint", .. })),
        "{broken:?}"
    );

    project.symbols.clear();
    let without_symbols = read(&project);
    let broken = broken_circuit_links(&without_symbols.circuits[0], without_symbols.catalog());
    let supplies = without_symbols.circuits[0].pages.iter().flat_map(|page| &page.supplies);
    let supplies: Vec<_> = supplies.map(|supply| LinkOwner::Supply(supply.id)).collect();
    assert!(!supplies.is_empty() && owners(broken).ends_with(&supplies));

    Arc::make_mut(&mut project.circuits[0]).components.remove(0);
    assert_eq!(on_board(&read(&project)), [vec![LinkOwner::Placement(r1)], loose.clone()].concat());

    project.circuits.clear();
    let without_circuit = read(&project);
    assert_eq!(without_circuit.boards[0].circuit, Some(circuit));
    assert_eq!(on_board(&without_circuit), [vec![LinkOwner::Board], loose].concat());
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
