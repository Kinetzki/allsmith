use serde_json::json;

use crate::support::{Bench, part_ref};

#[test]
fn a_model_is_exported_inside_the_project_only() {
    let bench = Bench::new();
    let made = bench.add_box("Plate", [40.0, 20.0, 10.0]);
    let export = |path: &str, overwrite: bool| {
        let item = part_ref(&made.part);
        bench.call("export_file", json!({ "item": item, "format": "step", "path": path, "overwrite": overwrite }))
    };
    let revision = bench.revision();
    assert_eq!(export("out/plate.step", false).unwrap(), json!({ "path": "out/plate.step" }));
    assert!(bench.repository.export("out/plate.step").unwrap().starts_with(b"fake Step"));
    let taken = export("out/plate.step", false).unwrap_err();
    assert_eq!(taken.code, "FILE_EXISTS");
    assert!(taken.message.starts_with("out/plate.step "), "the path is shown as it is: {taken}");
    let program = export("out/plate.bat", false).unwrap_err();
    assert_eq!((program.code.as_str(), &program.details["field"]), ("INVALID_ARGS", &json!("path")), "{program}");
    export("out/plate.step", true).unwrap();
    for outside in ["../plate.step", r"C:\plate.step", "/plate.step", r"\\server\share\plate.step"] {
        assert_eq!(export(outside, true).unwrap_err().code, "PATH_OUTSIDE_PROJECT", "{outside}");
    }
    assert_eq!(bench.revision(), revision, "exporting changes nothing");
}

#[test]
fn a_step_file_becomes_a_part_or_joins_one() {
    let bench = Bench::new();
    bench.repository.add_external("vendor/motor.step", "solid");
    let before = bench.revision();
    let imported = bench.change("import_step", json!({ "path": "vendor/motor.step" }));
    let part = bench.snapshot().project.parts[0].clone();
    assert_eq!(imported["features"], json!([{ "part": part.id, "feature": part.features[0].id }]));
    assert_eq!(imported["revision"], before + 1);

    let again = bench.change("import_step", json!({ "path": "vendor/motor.step", "part": part.id }));
    assert_eq!(again["features"].as_array().unwrap().len(), 1);
    assert_eq!(bench.snapshot().project.parts[0].features.len(), 2);

    assert_eq!(bench.refused("import_step", json!({ "path": "../motor.step" })).code, "PATH_OUTSIDE_PROJECT");
    assert_eq!(bench.refused("import_step", json!({ "path": "missing.step" })).code, "NOT_FOUND");
}
