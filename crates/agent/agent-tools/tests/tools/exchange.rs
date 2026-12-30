use allsmith_kicad_format::testing::BLINKER;
use serde_json::{Value, json};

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
fn t_tools_115_a_part_is_written_for_a_laser_cutter_and_a_printer() {
    let bench = Bench::new();
    let plate = bench.add_box("Plate", [40.0, 20.0, 10.0]);
    let lid = bench.add_box("Lid", [40.0, 20.0, 2.0]);
    let export = |arguments: Value| bench.call("export_file", arguments);
    let revision = bench.revision();
    let (item, face) = (part_ref(&plate.part), bench.face(&plate.part, [1, 0, 0]));

    let cutting = |more: Value, path: &str| {
        let mut arguments = json!({ "item": item, "format": "cutting", "path": path });
        arguments.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        export(arguments)
    };
    let side = cutting(json!({ "face": face }), "out/side.dxf").unwrap();
    assert_eq!(side["path"], "out/side.dxf");
    let mut sizes = side["size"].as_array().unwrap().iter().map(|size| size.as_f64().unwrap()).collect::<Vec<_>>();
    sizes.sort_by(f64::total_cmp);
    assert_eq!(sizes, [10.0, 20.0]);
    let drawn = cutting(json!({ "sketch": plate.sketch }), "out/plate.dxf").unwrap();
    assert_eq!(drawn, json!({ "path": "out/plate.dxf", "size": [40.0, 20.0] }));
    for path in ["out/side.dxf", "out/plate.dxf"] {
        assert!(String::from_utf8(bench.repository.export(path).unwrap()).unwrap().contains("LWPOLYLINE"), "{path}");
    }

    let printed = |item: Value, path: &str| export(json!({ "item": item, "format": "3mf", "path": path }));
    let both = json!({ "type": "parts", "id": [plate.part, lid.part] });
    let parts = json!([{ "name": "Plate", "size": [40.0, 20.0, 10.0] }, { "name": "Lid", "size": [40.0, 20.0, 2.0] }]);
    let case = printed(both.clone(), "out/case.3mf").unwrap();
    assert_eq!(case, json!({ "path": "out/case.3mf", "total": 2, "parts": parts }));
    let alone = printed(part_ref(&lid.part), "out/lid.3mf").unwrap();
    assert_eq!(alone, json!({ "path": "out/lid.3mf", "total": 1, "parts": [parts[1]] }));
    assert_eq!(bench.revision(), revision, "exporting changes nothing");

    let shapes = json!({ "face": face, "sketch": plate.sketch });
    for (refused, words) in [
        (cutting(json!({}), "a.dxf"), "either its `face` or its `sketch`"),
        (cutting(shapes, "a.dxf"), "either its `face` or its `sketch`"),
        (cutting(json!({ "face": face }), "a.svg"), "has to end in .dxf"),
        (printed(item.clone(), "a.stl"), "has to end in .3mf"),
        (printed(json!({ "type": "parts", "id": [] }), "a.3mf"), "at least one part"),
        (export(json!({ "item": both, "format": "stl", "path": "a.stl" })), "only 3mf"),
        (
            export(json!({ "item": item, "format": "step", "path": "a.step", "face": face })),
            "only for the format cutting",
        ),
    ] {
        let error = refused.unwrap_err();
        assert!(error.code == "INVALID_ARGS" && error.message.contains(words), "{error}");
    }
    assert_eq!(cutting(json!({ "face": face }), "../a.dxf").unwrap_err().code, "PATH_OUTSIDE_PROJECT");
    assert_eq!(printed(both, "../a.3mf").unwrap_err().code, "PATH_OUTSIDE_PROJECT");

    let hole = json!([{ "type": "circle", "label": "hole", "center": [5, 5], "radius": 2 }]);
    let spare = json!({ "part": plate.part, "plane": { "type": "xy" }, "shapes": hole });
    let spare = bench.change("add_sketch", spare)["sketch"].clone();
    bench.change("edit_feature", json!({ "part": plate.part, "feature": spare, "off": true }));
    let named = json!({ "total": 1, "first": [{ "part": "Plate", "feature": "Sketch 2" }] });
    for written in [cutting(json!({ "face": face }), "out/b.dxf"), printed(item.clone(), "out/b.3mf")] {
        assert_eq!(written.unwrap()["switched_off"], named);
    }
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

#[test]
fn a_kicad_project_arrives_with_what_was_lost_and_what_did_not_fit() {
    let bench = Bench::new();
    bench.add_kicad_project();
    let before = bench.revision();
    let imported = bench.change("import_kicad", json!({ "path": "vendor/blinker/blinker.kicad_pro" }));
    assert_eq!(imported["revision"], before + 1);
    let (left_out, differences) = (&imported["left_out"], &imported["differences"]);
    assert_eq!((&left_out["total"], &left_out["first"][0]["file"]), (&json!(5), &json!("blinker.kicad_dru")));
    assert_eq!(differences["total"], 5);
    let on_pad = json!({ "type": "net", "reference": "D1", "pad": "1", "circuit": "GND", "board": null });
    assert!(differences["first"].as_array().unwrap().contains(&on_pad), "{differences}");

    let nets = bench.call("get_circuit", json!({ "circuit": imported["circuit"], "list": "nets" })).unwrap();
    assert_eq!(nets["total"], 3, "{nets}");
    let board = bench.call("get_board", json!({ "board": imported["board"] })).unwrap();
    assert_eq!(board["circuit"], imported["circuit"], "{board}");
}

#[test]
fn t_tools_12_a_kicad_project_outside_the_project_folder_is_not_read() {
    let bench = Bench::new();
    let outside =
        ["../blinker/blinker.kicad_pro", r"C:\blinker\blinker.kicad_pro", r"\\server\share\blinker.kicad_pro"];
    for path in outside {
        for (file, text) in BLINKER {
            bench.repository.add_external(path.replace("blinker.kicad_pro", file), text);
        }
        let error = bench.refused("import_kicad", json!({ "path": path }));
        assert_eq!(error.code, "PATH_OUTSIDE_PROJECT", "{path}: {error}");
    }
    assert_eq!(bench.refused("import_kicad", json!({ "path": "blinker.kicad_pro" })).code, "NOT_FOUND");
}

#[test]
fn t_lib_08_an_agent_takes_a_single_footprint_from_inside_the_project() {
    let bench = Bench::new();
    let text = r#"(footprint "Clip" (version 20260206) (layer "F.Cu")
        (pad "1" smd rect (at 0 0) (size 1 0.5) (layers "F.Cu" "F.Mask")))"#;
    bench.repository.add_external("vendor/clip.kicad_mod", text);
    let imported = bench.change("import_kicad", json!({ "path": "vendor/clip.kicad_mod" }));
    assert_eq!((&imported["symbols"], &imported["footprints"]), (&json!([]), &json!(["Own:Clip"])));
    assert_eq!(imported["left_out"]["total"], 0);
    let shown = bench.call("get_library_item", json!({ "kind": "footprint", "name": "Own:Clip" })).unwrap();
    assert_eq!(shown["pads"], json!([{ "number": "1", "at": [0.0, 0.0], "size": [1.0, 0.5], "angle": 0.0 }]));
    let outside = bench.refused("import_kicad", json!({ "path": "../clip.kicad_mod" }));
    assert_eq!(outside.code, "PATH_OUTSIDE_PROJECT");
}
