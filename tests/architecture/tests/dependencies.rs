//! The dependency direction from `docs/design/cad-foundation.md`, section 3.
//! Add an edge here only together with a row in the design's Seams table.

use std::{collections::BTreeSet, process::Command};

use serde_json::Value;

const PREFIX: &str = "allsmith-";

/// Each crate with the workspace crates its production code may use.
const ALLOWED: &[(&str, &[&str])] = &[
    ("mesh-data", &[]),
    ("doc-model", &[]),
    ("sketch-solver", &["doc-model"]),
    ("assembly-solver", &["doc-model", "kernel-proto", "shape-refs"]),
    ("rebuilder", &["doc-model", "kernel-proto", "sketch-solver"]),
    (
        "session",
        &[
            "assembly-solver",
            "doc-model",
            "drawing-engine",
            "drawing-exporter",
            "kernel-proto",
            "mesh-data",
            "project-store",
            "rebuilder",
            "sheet-model",
        ],
    ),
    ("sheet-model", &["doc-model"]),
    ("drawing-engine", &["doc-model", "kernel-proto", "shape-refs", "sheet-model"]),
    ("drawing-exporter", &["doc-model", "sheet-model"]),
    ("kernel-proto", &["doc-model", "mesh-data"]),
    ("shape-refs", &["doc-model", "kernel-proto"]),
    ("occt-bridge", &[]),
    ("kernel-client", &["kernel-proto"]),
    ("kernel-worker", &["doc-model", "kernel-proto", "mesh-data", "occt-bridge", "shape-refs"]),
    ("project-store", &[]),
    ("script-sandbox", &[]),
    ("agent-tools", &["doc-model", "kernel-proto", "mesh-data", "renderer", "script-sandbox", "session"]),
    ("attach-channel", &["agent-tools"]),
    ("cad-mcp", &["agent-tools", "attach-channel", "kernel-client", "project-store", "session"]),
    ("renderer", &["mesh-data"]),
    ("renderer-web", &["mesh-data", "renderer"]),
    (
        "desktop",
        &[
            "agent-tools",
            "attach-channel",
            "doc-model",
            "kernel-client",
            "kernel-proto",
            "mesh-data",
            "project-store",
            "session",
            "sheet-model",
        ],
    ),
    ("architecture-tests", &[]),
    ("e2e-tests", &[]),
    ("mcp-test-client", &[]),
];

#[test]
fn crates_depend_only_on_what_the_design_allows() {
    let output = Command::new(env!("CARGO"))
        .args(["metadata", "--format-version", "1", "--no-deps", "--offline"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("cargo metadata runs");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let metadata: Value = serde_json::from_slice(&output.stdout).expect("cargo metadata is JSON");

    let short = |name: &Value| {
        let name = name.as_str().expect("names are strings");
        name.strip_prefix(PREFIX).unwrap_or(name).to_owned()
    };
    let packages = metadata["packages"].as_array().expect("packages");
    let members: BTreeSet<String> = packages.iter().map(|package| short(&package["name"])).collect();

    let mut violations = Vec::new();
    for package in packages {
        let name = short(&package["name"]);
        let Some((_, allowed)) = ALLOWED.iter().find(|(crate_name, _)| *crate_name == name) else {
            violations.push(format!("{name} is not listed in ALLOWED"));
            continue;
        };
        let dependencies = package["dependencies"].as_array().expect("dependencies").iter();
        let in_production = dependencies.filter(|dependency| dependency["kind"].as_str() != Some("dev"));
        let used: BTreeSet<_> = in_production.map(|dependency| short(&dependency["name"])).collect();
        for target in used.intersection(&members).filter(|target| !allowed.contains(&target.as_str())) {
            violations.push(format!("{name} must not depend on {target}"));
        }
        for target in allowed.iter().filter(|target| !used.contains(**target)) {
            violations.push(format!("{name} may depend on {target} but does not, so the entry can go"));
        }
    }
    assert!(violations.is_empty(), "{}", violations.join("\n"));
}
