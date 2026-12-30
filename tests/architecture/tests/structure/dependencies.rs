//! The dependency direction from `docs/design/cad-foundation.md`, section 3.
//! Add an edge here only together with a row in the design's Seams table.

use std::{collections::BTreeSet, path::Path, process::Command};

use serde_json::Value;

const PREFIX: &str = "allsmith-";

/// The folders under `crates` from the bottom up. A crate may use its own folder and those below it, but none beside it:
/// `routing` and `simulation` do not know each other (D56).
const FOLDERS: &[&[&str]] = &[
    &["processes", "shared", "storage"],
    &["documents"],
    &["circuits", "geometry", "rendering"],
    &["boards", "drawings", "modeling"],
    &["library"],
    &["session"],
    &["routing", "simulation"],
    &["agent"],
];

/// Each crate with the workspace crates its production code may use.
const ALLOWED: &[(&str, &[&str])] = &[
    ("mesh-data", &[]),
    ("ids", &[]),
    ("csv-table", &[]),
    ("doc-checks", &[]),
    ("fasteners", &[]),
    ("formula", &[]),
    ("lettering", &[]),
    ("stroke-font", &[]),
    ("flat-scene", &[]),
    ("electronics-state", &["electronics-model"]),
    ("simulation-state", &["electronics-model"]),
    ("electronics-model", &["doc-checks", "ids", "stroke-font"]),
    ("doc-model", &["doc-checks", "electronics-model", "formula", "ids"]),
    ("netlister", &["electronics-model", "electronics-state"]),
    ("circuit-drafter", &["doc-model", "electronics-model", "electronics-state"]),
    ("circuit-checker", &["electronics-model", "electronics-state"]),
    ("copper-geometry", &["electronics-model", "electronics-state"]),
    ("copper-filler", &["copper-geometry", "electronics-model", "electronics-state"]),
    ("board-checker", &["copper-geometry", "electronics-model", "electronics-state"]),
    ("track-tool", &["board-checker", "copper-geometry", "electronics-model", "electronics-state"]),
    ("board-tools", &["board-checker", "copper-filler", "copper-geometry", "electronics-model", "electronics-state"]),
    ("board-sync", &["copper-geometry", "electronics-model", "electronics-state"]),
    ("placer", &["electronics-model", "electronics-state"]),
    ("stand-in", &["doc-model", "electronics-model", "sketch-outline"]),
    ("shape-placer", &["electronics-model", "mesh-data"]),
    ("fabrication-writer", &["csv-table", "electronics-model", "electronics-state"]),
    (
        "board-solid",
        &[
            "board-surface",
            "doc-model",
            "electronics-model",
            "electronics-state",
            "kernel-proto",
            "mesh-data",
            "shape-refs",
            "sketch-outline",
            "stand-in",
        ],
    ),
    ("kicad-format", &["electronics-model", "electronics-state", "model-maker", "model-reader"]),
    ("part-library", &["electronics-model", "kicad-format"]),
    ("model-reader", &[]),
    ("model-maker", &["electronics-model"]),
    ("part-maker", &["copper-geometry", "doc-checks", "electronics-model"]),
    ("flat-view", &["electronics-model", "electronics-state", "flat-scene"]),
    ("board-surface", &["electronics-model", "electronics-state", "flat-view", "mesh-data"]),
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
    ("sketch-outline", &["doc-model", "electronics-model"]),
    ("sketch-solver", &["doc-model"]),
    ("sketch-tools", &["doc-model", "sketch-outline"]),
    ("part-templates", &["doc-model", "fasteners", "formula", "sketch-outline", "sketch-tools"]),
    ("assembly-exploder", &["doc-model", "mesh-data"]),
    ("assembly-solver", &["doc-model", "kernel-proto", "shape-refs"]),
    ("rebuilder", &["doc-model", "kernel-proto", "mesh-data", "sketch-solver"]),
    (
        "session",
        &[
            "assembly-exploder",
            "assembly-solver",
            "board-solid",
            "board-surface",
            "board-tools",
            "circuit-checker",
            "circuit-drafter",
            "doc-model",
            "drawing-engine",
            "drawing-exporter",
            "electronics-builder",
            "electronics-model",
            "electronics-state",
            "fabrication-writer",
            "flat-files",
            "flat-scene",
            "flat-view",
            "kernel-proto",
            "kicad-format",
            "mesh-data",
            "model-reader",
            "part-library",
            "part-templates",
            "placer",
            "project-store",
            "rebuilder",
            "shape-placer",
            "sheet-model",
            "sketch-outline",
            "sketch-tools",
            "track-tool",
        ],
    ),
    ("curve-meter", &["electronics-model", "simulation-state"]),
    ("curve-reader", &["electronics-model", "simulation-state"]),
    (
        "deck-writer",
        &["doc-checks", "electronics-model", "electronics-state", "model-maker", "model-reader", "simulation-state"],
    ),
    ("run-planner", &["doc-checks", "electronics-model", "simulation-state"]),
    ("simulator-client", &["helper-process"]),
    (
        "simulation-jobs",
        &[
            "csv-table",
            "curve-meter",
            "curve-reader",
            "deck-writer",
            "doc-checks",
            "electronics-model",
            "electronics-state",
            "ids",
            "run-planner",
            "session",
            "simulation-state",
            "simulator-client",
        ],
    ),
    ("specctra", &["copper-geometry", "electronics-model", "electronics-state"]),
    ("helper-process", &[]),
    ("router-client", &["helper-process"]),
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
    ("drawing-engine", &["doc-model", "kernel-proto", "lettering", "shape-refs", "sheet-model"]),
    ("drawing-exporter", &["doc-model", "flat-files", "flat-scene", "lettering", "sheet-model", "stroke-font"]),
    ("flat-files", &["mesh-data"]),
    ("kernel-proto", &["doc-model", "mesh-data"]),
    ("shape-refs", &["doc-model", "kernel-proto"]),
    ("occt-bridge", &[]),
    ("kernel-client", &["kernel-proto"]),
    (
        "kernel-worker",
        &["doc-model", "kernel-proto", "lettering", "mesh-data", "occt-bridge", "shape-refs", "sketch-outline"],
    ),
    ("project-store", &[]),
    ("script-sandbox", &[]),
    (
        "agent-tools",
        &[
            "doc-model",
            "electronics-model",
            "electronics-state",
            "fasteners",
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
            "simulation-jobs",
        ],
    ),
    ("mcp-handler", &["agent-tools"]),
    ("attach-channel", &["agent-tools"]),
    ("agent-port", &[]),
    (
        "cad-mcp",
        &[
            "agent-tools",
            "attach-channel",
            "kernel-client",
            "mcp-handler",
            "part-library",
            "project-store",
            "router-client",
            "routing-jobs",
            "session",
            "simulation-jobs",
            "simulator-client",
        ],
    ),
    ("renderer", &["flat-scene", "mesh-data"]),
    ("renderer-web", &["flat-scene", "mesh-data", "renderer"]),
    (
        "desktop",
        &[
            "agent-port",
            "agent-tools",
            "attach-channel",
            "doc-model",
            "electronics-model",
            "flat-scene",
            "kernel-client",
            "kernel-proto",
            "mcp-handler",
            "mesh-data",
            "part-library",
            "project-store",
            "router-client",
            "routing-jobs",
            "session",
            "sheet-model",
            "simulation-jobs",
            "simulator-client",
        ],
    ),
    ("architecture-tests", &[]),
    ("e2e-tests", &[]),
    ("mcp-test-client", &[]),
];

struct Member {
    name: String,
    /// The one under `crates`. The app and the tests that span several crates have none.
    folder: Option<String>,
    /// Other members that its production code uses.
    uses: BTreeSet<String>,
}

fn members() -> Vec<Member> {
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
    let names: BTreeSet<String> = packages.iter().map(|package| short(&package["name"])).collect();
    let crates = Path::new(metadata["workspace_root"].as_str().expect("a folder")).join("crates");
    let member = |package: &Value| {
        let manifest = Path::new(package["manifest_path"].as_str().expect("a file"));
        let folder = manifest.strip_prefix(&crates).ok().and_then(|below| below.iter().next());
        let dependencies = package["dependencies"].as_array().expect("dependencies").iter();
        let in_production = dependencies.filter(|dependency| dependency["kind"].as_str() != Some("dev"));
        let used: BTreeSet<_> = in_production.map(|dependency| short(&dependency["name"])).collect();
        Member {
            name: short(&package["name"]),
            folder: folder.map(|folder| folder.to_string_lossy().into_owned()),
            uses: used.intersection(&names).cloned().collect(),
        }
    };
    packages.iter().map(member).collect()
}

#[test]
fn t_arch_01_crates_depend_only_on_what_the_design_allows() {
    let mut violations = Vec::new();
    for Member { name, uses, .. } in members() {
        let Some((_, allowed)) = ALLOWED.iter().find(|(member, _)| *member == name) else {
            violations.push(format!("{name} is not listed in ALLOWED"));
            continue;
        };
        for target in uses.iter().filter(|target| !allowed.contains(&target.as_str())) {
            violations.push(format!("{name} must not depend on {target}"));
        }
        for target in allowed.iter().filter(|target| !uses.contains(**target)) {
            violations.push(format!("{name} may depend on {target} but does not, so the entry can go"));
        }
    }
    assert!(violations.is_empty(), "{}", violations.join("\n"));
}

#[test]
fn t_arch_02_t_arch_10_folders_build_only_on_those_below_them() {
    let members = members();
    let level = |folder: &str| FOLDERS.iter().position(|level| level.contains(&folder));
    let mut violations = Vec::new();
    for Member { name, folder, uses } in &members {
        let Some(folder) = folder else { continue };
        let Some(own) = level(folder) else {
            violations.push(format!("crates/{folder} has no place in FOLDERS"));
            continue;
        };
        for used in members.iter().filter(|member| uses.contains(&member.name)) {
            let other = used.folder.as_deref();
            let is_below = other.and_then(level).is_some_and(|other| other < own);
            if other != Some(folder.as_str()) && !is_below {
                violations.push(format!("{name} in crates/{folder} must not use {} in {other:?}", used.name));
            }
        }
    }
    let known: BTreeSet<&str> = members.iter().filter_map(|member| member.folder.as_deref()).collect();
    for folder in FOLDERS.iter().copied().flatten().filter(|folder| !known.contains(**folder)) {
        violations.push(format!("crates/{folder} is gone, so its name can go from FOLDERS"));
    }
    assert!(violations.is_empty(), "{}", violations.join("\n"));
}
