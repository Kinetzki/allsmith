//! The real simulator, used by an agent.

use std::{
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

use allsmith_session::HostMode;
use serde_json::json;

use crate::support::{
    agent::Agent,
    filter::{assert_is_charged, rc_filter, simulate},
    open,
};

/// Every file in the folder, and when it was written.
fn files(folder: &Path) -> Vec<(PathBuf, SystemTime)> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).unwrap().map(Result::unwrap) {
        if entry.file_type().unwrap().is_dir() {
            found.extend(files(&entry.path()));
        } else {
            found.push((entry.path(), entry.metadata().unwrap().modified().unwrap()));
        }
    }
    found
}

#[test]
fn t_e2e_20_an_agent_without_the_app_draws_a_circuit_and_simulates_it() {
    let folder = tempfile::tempdir().unwrap();
    let mut agent = Agent::start(folder.path());
    let circuit = rc_filter(&mut agent);
    let (before, saved) = (agent.read("get_model", json!({})), files(folder.path()));
    let simulated = simulate(&mut agent, &circuit);
    assert_is_charged(&simulated);
    assert_eq!(simulated["rests_on"]["left_out"], json!([]));
    assert_eq!(simulated["rests_on"]["held"], json!([]));
    assert_eq!(agent.read("get_model", json!({})), before);
    assert_eq!(files(folder.path()), saved, "a simulation writes nothing into the project");
    agent.client.finish();

    let session = open(folder.path(), HostMode::App);
    let project = &session.snapshot().project;
    assert_eq!((project.circuits.len(), project.circuits[0].name.as_str()), (1, "Filter"));
    assert_eq!((project.parts.len(), project.boards.len()), (0, 0));
}
