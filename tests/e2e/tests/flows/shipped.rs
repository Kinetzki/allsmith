//! The folder that a user gets, away from the sources and from everything that they are built with.

use std::{
    env, fs,
    path::{Path, PathBuf},
};

use allsmith_mcp_test_client::Client;
use serde_json::json;

use crate::support::{
    agent::{Agent, is_over},
    divider::placed_divider,
    filter::{assert_is_charged, rc_filter, simulate},
};

const FOLDER_VARIABLE: &str = "ALLSMITH_SHIPPED_FOLDER";
/// With each of these a licence comes along, or a list of who wrote it.
const LICENSED: [&str; 7] = [
    "Open CASCADE Technology",
    "FFmpeg",
    "FreeImage",
    "Freerouting",
    "OpenJDK",
    "ngspice",
    "KiCad symbol and footprint libraries",
];

fn shipped() -> PathBuf {
    let portable = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/release/bundle/portable/allsmith");
    let folder = env::var_os(FOLDER_VARIABLE).map_or(portable, PathBuf::from);
    assert!(folder.join("cad-mcp.exe").is_file(), "{} has no programs; run `npm run portable`", folder.display());
    folder
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let goal = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &goal);
        } else {
            fs::copy(entry.path(), goal).unwrap();
        }
    }
}

#[test]
#[ignore = "needs `npm run portable`; ALLSMITH_SHIPPED_FOLDER names another folder, such as an installed one"]
fn t_e2e_14_t_e2e_24_what_ships_works_without_the_sources() {
    let elsewhere = tempfile::tempdir().unwrap();
    // Java and the geometry libraries have to cope with names like these.
    let programs = elsewhere.path().join("Jürgen's programs");
    copy(&shipped(), &programs);
    let licenses = fs::read_to_string(programs.join("licenses/third-party.txt")).unwrap();
    for name in LICENSED {
        assert!(licenses.contains(name), "there is no licence for {name}");
    }
    for file in [
        "licenses/allsmith.txt",
        "router/licenses/freerouting.txt",
        "router/runtime/legal/java.base/LICENSE",
        "simulator/licenses/ngspice.txt",
        "simulator/README.txt",
    ] {
        assert!(programs.join(file).is_file(), "{file} is missing");
    }

    let project = elsewhere.path().join("project");
    fs::create_dir(&project).unwrap();
    let mut agent = Agent::at(Client::start_shipped(&programs.join("cad-mcp.exe"), &project));
    let part = agent.plate_with_a_hole();
    assert!(agent.picture(&part).len() > 1_000);
    let (_, board) = placed_divider(&mut agent);
    let routed = agent.route(&board, is_over);
    assert_eq!((&routed["state"], &routed["open_connections"]), (&json!("done"), &json!(0)), "{routed}");
    let item = json!({ "type": "board", "id": board });
    agent.read("export_file", json!({ "item": item, "format": "fabrication", "path": "divider.zip" }));
    let circuit = rc_filter(&mut agent);
    assert_is_charged(&simulate(&mut agent, &circuit));
    agent.client.finish();
    assert!(project.join("divider.zip").is_file());
}
