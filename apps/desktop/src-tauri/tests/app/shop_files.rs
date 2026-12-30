//! Files for laser cutters and 3D printers, as the window asks for them.

use std::fs;

use allsmith_desktop_lib::exchange::{cut_as_user, print_as_user};
use allsmith_doc_model::{PartId, ShapeKind, ShapeRef};
use allsmith_session::{ErrorCode, FlatShape, testing::samples::box_part};
use serde_json::json;
use tempfile::TempDir;

use crate::support::{Window, on_disk};

struct Shop {
    window: Window,
    folder: TempDir,
    parts: [PartId; 2],
    face: FlatShape,
    sketch: FlatShape,
}

impl Shop {
    fn new() -> Self {
        let window = Window::new(|disk| (on_disk(), vec![disk.to_owned()]), false);
        window.open(window.disk.path());
        let [plate, lid] = ["Plate: left", "Lid"].map(|name| {
            let sample = box_part(name, [30.0, 20.0, 5.0]);
            window.call("change_apply", json!({ "commands": sample.commands, "label": null }));
            sample
        });
        let name = format!("{}/cap/end", plate.extrude);
        let face =
            FlatShape::Face { part: plate.part, face: ShapeRef { kind: ShapeKind::Face, name, neighbors: vec![] } };
        let sketch = FlatShape::Sketch { part: plate.part, sketch: plate.sketch };
        Self { window, folder: TempDir::new().unwrap(), parts: [plate.part, lid.part], face, sketch }
    }
}

#[test]
fn t_session_120_the_user_is_asked_for_a_file_with_a_fitting_name() {
    let shop = Shop::new();
    let session = shop.window.session();
    let mut names = Vec::new();
    let file = shop.folder.path().join("picked");
    for shape in [&shop.face, &shop.sketch] {
        // An existing file is one that the user has agreed to replace.
        fs::write(&file, "old").unwrap();
        let written = cut_as_user(&session, shape.clone(), |name| {
            names.push(name.to_owned());
            Ok(Some(file.clone()))
        });
        assert_eq!(written.unwrap().unwrap().size, [30.0, 20.0]);
        assert!(fs::read_to_string(&file).unwrap().contains("LWPOLYLINE"));
    }
    for parts in [&shop.parts[..], &shop.parts[1..]] {
        let written = print_as_user(&session, parts.to_vec(), |name| {
            names.push(name.to_owned());
            Ok(Some(file.clone()))
        });
        assert_eq!(written.unwrap().unwrap().parts.len(), parts.len());
        assert!(fs::read(&file).unwrap().starts_with(b"PK"));
    }
    let project = session.snapshot().project.name.clone();
    assert_eq!(names, ["Plate: left", "Plate: left Sketch 1", &project, "Lid"]);
}

#[test]
fn t_session_120_nobody_picks_a_file_in_vain() {
    let shop = Shop::new();
    let session = shop.window.session();
    let gone = FlatShape::Sketch { part: PartId::new(), sketch: allsmith_doc_model::FeatureId::new() };
    let refused = cut_as_user(&session, gone, |_| panic!("a file"));
    assert_eq!(refused.unwrap_err().code, ErrorCode::NotFound);
    let refused = print_as_user(&session, vec![shop.parts[0], PartId::new()], |_| panic!("a file"));
    assert_eq!(refused.unwrap_err().code, ErrorCode::NotFound);

    let cancelled = cut_as_user(&session, shop.face.clone(), |_| Ok(None)).unwrap();
    assert!(cancelled.is_none() && print_as_user(&session, shop.parts.to_vec(), |_| Ok(None)).unwrap().is_none());
    assert_eq!(fs::read_dir(shop.folder.path()).unwrap().count(), 0);
}
