//! Files in and out. The project store keeps agents inside the project folder.

use std::{collections::BTreeSet, path::Path};

use allsmith_doc_model::PartId;
use allsmith_session::{Actor, ExportFormat, ExportRequest, Snapshot};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::model::ItemRef;
use crate::{
    AgentTools, ToolOutput,
    changes::{self, to_json},
    tool::{Outcome, Tool},
};

const IMPORT_STEP: &str = "\
Brings a STEP file in as fixed geometry that later features can cut, fillet and so on. `path` must lie inside the \
project folder. Without `part` a new part is made for it. The reply lists the new `features` and their `part`, with a \
`remark` when something in the file could not be used. The file is copied into the project, so the original may move or \
change afterwards.

Example: import_step {base_revision, path: \"vendor/motor.step\"}";

const EXPORT_FILE: &str = "\
Writes a file inside the project folder and returns its `path`. Formats: step and stl for a part or assembly, pdf and \
dxf for a drawing. The file name has to end in .step or .stp, .stl, .pdf or .dxf to match. Relative paths start at the \
project folder. An existing file is only replaced with `overwrite` true. This does not save the project.

Example: export_file {item: {type: \"part\", id: \"<uuid>\"}, format: \"step\", path: \"exports/bracket.step\"}";

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ImportStep {
    /// The `revision` of the last result you read.
    base_revision: u64,
    path: String,
    /// Adds the geometry to this part instead of a new one.
    part: Option<PartId>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ExportFile {
    item: ItemRef,
    format: ExportFormat,
    path: String,
    #[serde(default)]
    overwrite: bool,
}

pub fn tools() -> Vec<Tool> {
    vec![
        Tool::app("import_step", IMPORT_STEP, import_step).additive(),
        Tool::app("export_file", EXPORT_FILE, export_file),
    ]
}

fn import_step(tools: &AgentTools, arguments: ImportStep) -> Outcome<ToolOutput> {
    let ImportStep { base_revision, path, part } = arguments;
    let session = tools.session();
    let known: BTreeSet<_> = features(&session.snapshot()).map(|(_, feature)| feature).collect();
    let outcome = session.import_step(Actor::Agent, Some(base_revision), Path::new(&path), part)?;
    let snapshot = session.snapshot();
    let new = features(&snapshot).filter(|(_, feature)| !known.contains(feature)).map(|(part, feature)| {
        let mut shown = json!({ "part": part, "feature": feature });
        let status = snapshot.parts.get(&part).and_then(|state| state.features.get(&feature));
        if let Some(remark) = to_json(&status)?.get("remark") {
            shown["remark"] = remark.clone();
        }
        Ok(shown)
    });
    let new = new.collect::<Outcome<Vec<_>>>()?;
    Ok(ToolOutput::Json { value: changes::describe(&snapshot, &outcome, vec![("features", json!(new))])? })
}

fn features(snapshot: &Snapshot) -> impl Iterator<Item = (PartId, allsmith_doc_model::FeatureId)> {
    let parts = snapshot.project.parts.iter();
    parts.flat_map(|part| part.features.iter().map(|feature| (part.id, feature.id)))
}

fn export_file(tools: &AgentTools, arguments: ExportFile) -> Outcome<ToolOutput> {
    let ExportFile { item, format, path, overwrite } = arguments;
    let path = tools.session().export(ExportRequest {
        actor: Actor::Agent,
        target: item.into(),
        format,
        path: path.into(),
        overwrite,
    })?;
    Ok(ToolOutput::Json { value: json!({ "path": path }) })
}
