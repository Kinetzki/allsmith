//! A drawing of another program on its way into a sketch.

use std::path::{Path, PathBuf};

use allsmith_desktop_lib::dxf::{PickedDxf, read_picked};
use allsmith_doc_model::{FeatureId, PartId};
use allsmith_session::{ErrorCode, FlatFileKind, FlatFileUnit, LeftOutOfFlatFile, SessionError};
use serde_json::{Value, json};

use crate::support::{Window, on_disk};

/// A line that goes 2 to the right and 1 up, and a text.
const LINE: &str = "0\nSECTION\n2\nENTITIES\n0\nLINE\n8\n0\n10\n0\n20\n0\n11\n2\n21\n1\n0\nTEXT\n8\n0\n10\n0\n20\n0\n\
    40\n1\n1\nTwo by one\n0\nENDSEC\n0\nEOF\n";

/// A saved project with a part and an empty sketch.
struct Desk {
    window: Window,
    folder: PathBuf,
    part: PartId,
    sketch: FeatureId,
}

impl Desk {
    fn new() -> Self {
        let mut folder = PathBuf::new();
        let connect = |disk: &Path| {
            folder = disk.join("Plate");
            std::fs::create_dir(&folder).unwrap();
            (on_disk(), vec![folder.clone()])
        };
        let window = Window::new(connect, false);
        window.open(&folder);
        let (part, sketch) = (PartId::new(), FeatureId::new());
        let empty = json!({ "plane": { "type": "xy", "offset": 0.0 }, "entities": [], "constraints": [] });
        let step = json!({ "id": sketch, "name": "Outline", "kind": { "type": "sketch", "sketch": empty } });
        let commands = json!([
            { "type": "add_part", "id": part, "name": "Plate" },
            { "type": "add_feature", "part": part, "feature": step, "after": null },
        ]);
        window.call("change_apply", json!({ "commands": commands, "label": null }));
        Self { window, folder, part, sketch }
    }

    /// Outside of the project, where an agent could not read it.
    fn file(&self, name: &str, contents: &str) -> PathBuf {
        let file = self.folder.with_file_name(name);
        std::fs::write(&file, contents).unwrap();
        file
    }

    fn pick(&self, answer: Option<&Path>) -> Result<Option<PickedDxf>, SessionError> {
        let project = self.window.desktop().projects.opened().unwrap();
        read_picked(&project, || Ok(answer.map(Path::to_owned)))
    }

    fn insertion(&self, file: &Path) -> Value {
        let insertion = json!({ "path": file, "unit": "cm", "center": [100.0, 0.0], "construction": false });
        json!({ "part": self.part, "sketch": self.sketch, "insertion": insertion })
    }

    fn snapshot(&self) -> Value {
        self.window.call("query_snapshot", json!({ "known": null }))["snapshot"].take()
    }
}

#[test]
fn t_shell_62_a_picked_dxf_file_tells_its_size_and_is_inserted() {
    let desk = Desk::new();
    let file = desk.file("line.dxf", LINE);
    let picked = desk.pick(Some(&file)).unwrap().unwrap();
    assert_eq!(picked.path, file);
    let drawing = picked.drawing;
    assert_eq!((drawing.corners, drawing.entities.len()), ([[0.0, 0.0], [2.0, 1.0]], 3));
    assert_eq!((drawing.unit, drawing.names_unit), (FlatFileUnit::Millimetre, false));
    assert_eq!(drawing.left_out, [LeftOutOfFlatFile { kind: FlatFileKind::Text, count: 1 }]);

    let in_inches = desk.window.call("dxf_read", json!({ "path": file, "unit": "in" }));
    assert_eq!(in_inches["corners"], json!([[0.0, 0.0], [50.8, 25.4]]));
    let before = desk.snapshot();
    let inserted = desk.window.call("dxf_insert", desk.insertion(&file));
    assert_eq!(inserted["drawing"]["corners"], json!([[90.0, -5.0], [110.0, 5.0]]));
    let after = desk.snapshot();
    assert_eq!(after["undo"], json!({ "label": "Insert DXF file", "actor": "user" }));
    let drawn = &after["project"]["parts"][0]["features"][0]["kind"]["sketch"]["entities"];
    assert_eq!(drawn, &inserted["drawing"]["entities"]);
    desk.window.call("change_undo", json!({}));
    assert_eq!(desk.snapshot()["project"], before["project"]);
}

#[test]
fn t_shell_62_nothing_happens_when_the_window_for_files_is_closed_or_the_file_cannot_be_read() {
    let desk = Desk::new();
    let before = desk.snapshot();
    assert_eq!(desk.pick(None).unwrap(), None);
    let broken = desk.file("broken.dxf", "This is a letter.");
    let missing = broken.with_file_name("missing.dxf");
    for (file, expected) in [(&broken, ErrorCode::ImportFailed), (&missing, ErrorCode::NotFound)] {
        assert_eq!(desk.pick(Some(file)).unwrap_err().code, expected);
    }

    let unseen = desk.file("line.dxf", LINE);
    for file in [&unseen, &broken] {
        for (command, arguments) in
            [("dxf_read", json!({ "path": file, "unit": "in" })), ("dxf_insert", desk.insertion(file))]
        {
            let refusal = desk.window.refusal(command, arguments);
            let expected = (&json!("INVALID_ARGS"), &json!("that file was not picked in this project"));
            assert_eq!((&refusal["code"], &refusal["message"]), expected, "{command}");
        }
    }
    assert_eq!(desk.snapshot(), before);
}
