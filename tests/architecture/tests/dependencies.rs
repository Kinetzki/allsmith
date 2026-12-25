//! The dependency direction from `docs/design/cad-foundation.md`, section 3.
//! Add an edge here only together with a row in the design's Seams table.

use std::{collections::BTreeSet, process::Command};

use serde_json::Value;

const PREFIX: &str = "allsmith-";

/// Each crate with the workspace crates its production code may use.
const ALLOWED: &[(&str, &[&str])] = &[
    ("mesh-data", &[]),
    ("ids", &[]),
    ("doc-checks", &[]),
    ("stroke-font", &[]),
    ("flat-scene", &[]),
    ("electronics-state", &["electronics-model"]),
    ("electronics-model", &["doc-checks", "ids", "stroke-font"]),
    ("doc-model", &["doc-checks", "electronics-model", "ids"]),
    ("netlister", &["electronics-model", "electronics-state"]),
    ("circuit-drafter", &["doc-model", "electronics-model", "electronics-state"]),
    ("circuit-checker", &["electronics-model", "electronics-state"]),
    ("copper-geometry", &["electronics-model", "electronics-state"]),
    ("copper-filler", &["copper-geometry", "electronics-model", "electronics-state"]),
    ("board-checker", &["copper-geometry", "electronics-model", "electronics-state"]),
    ("track-tool", &["board-checker", "copper-geometry", "electronics-model", "electronics-state"]),
    ("board-sync", &["copper-geometry", "electronics-model", "electronics-state"]),
    ("placer", &["electronics-model", "electronics-state"]),
    ("fabrication-writer", &["electronics-model", "electronics-state"]),
    (
        "board-solid",
        &[
            "doc-model",
            "electronics-model",
            "electronics-state",
            "kernel-proto",
            "mesh-data",
            "shape-refs",
            "sketch-outline",
        ],
    ),
    ("kicad-format", &["electronics-model", "electronics-state"]),
    ("part-library", &["electronics-model", "kicad-format"]),
    ("part-maker", &["copper-geometry", "doc-checks", "electronics-model"]),
    ("flat-view", &["electronics-model", "electronics-state", "flat-scene"]),
    (
        "electronics-builder",
        &[
            "board-checker",
            "board-sync",
            "circuit-checker",
            "copper-filler",
            "copper-geometry",
            "doc-model",
            "electronics-model",
            "electronics-state",
            "netlister",
            "sketch-outline",
        ],
    ),
    ("sketch-outline", &["doc-model"]),
    ("sketch-solver", &["doc-model"]),
    ("assembly-solver", &["doc-model", "kernel-proto", "shape-refs"]),
    ("rebuilder", &["doc-model", "kernel-proto", "mesh-data", "sketch-solver"]),
    (
        "session",
        &[
            "assembly-solver",
            "board-solid",
            "circuit-drafter",
            "doc-model",
            "drawing-engine",
            "drawing-exporter",
            "electronics-builder",
            "electronics-model",
            "electronics-state",
            "fabrication-writer",
            "flat-scene",
            "flat-view",
            "kernel-proto",
            "kicad-format",
            "mesh-data",
            "part-library",
            "placer",
            "project-store",
            "rebuilder",
            "sheet-model",
            "track-tool",
        ],
    ),
    ("specctra", &["copper-geometry", "electronics-model", "electronics-state"]),
    ("router-client", &[]),
    (
        "routing-jobs",
        &[
            "board-checker",
            "copper-geometry",
            "electronics-model",
            "electronics-state",
            "ids",
            "router-client",
            "session",
            "specctra",
        ],
    ),
    ("sheet-model", &["doc-model"]),
    ("drawing-engine", &["doc-model", "kernel-proto", "shape-refs", "sheet-model"]),
    ("drawing-exporter", &["doc-model", "sheet-model"]),
    ("kernel-proto", &["doc-model", "mesh-data"]),
    ("shape-refs", &["doc-model", "kernel-proto"]),
    ("occt-bridge", &[]),
    ("kernel-client", &["kernel-proto"]),
    ("kernel-worker", &["doc-model", "kernel-proto", "mesh-data", "occt-bridge", "shape-refs", "sketch-outline"]),
    ("project-store", &[]),
    ("script-sandbox", &[]),
    (
        "agent-tools",
        &[
            "doc-model",
            "electronics-model",
            "electronics-state",
            "flat-scene",
            "ids",
            "kernel-proto",
            "mesh-data",
            "part-library",
            "part-maker",
            "renderer",
            "routing-jobs",
            "script-sandbox",
            "session",
        ],
    ),
    ("attach-channel", &["agent-tools"]),
    (
        "cad-mcp",
        &[
            "agent-tools",
            "attach-channel",
            "kernel-client",
            "part-library",
            "project-store",
            "router-client",
            "routing-jobs",
            "session",
        ],
    ),
    ("renderer", &["flat-scene", "mesh-data"]),
    ("renderer-web", &["flat-scene", "mesh-data", "renderer"]),
    (
        "desktop",
        &[
            "agent-tools",
            "attach-channel",
            "doc-model",
            "electronics-model",
            "flat-scene",
            "kernel-client",
            "kernel-proto",
            "mesh-data",
            "part-library",
            "project-store",
            "router-client",
            "routing-jobs",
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
