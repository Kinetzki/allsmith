//! Files in and out. The project store keeps agents inside the project folder.

use std::{collections::BTreeSet, path::Path};

use allsmith_doc_model::{AssemblyId, BoardId, CircuitId, DrawingId, JobId, ModelRef, PartId};
use allsmith_electronics_model::{NetName, Quantity};
use allsmith_session::{
    Actor, CopperToOrder, ExportFormat, ExportRequest, ExportTarget, ImportedParts, OpenedKicad, Snapshot, TooFine,
    is_part_file,
};
use allsmith_simulation_jobs::TableRequest;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{assemblies::boxed, simulation};
use crate::{
    AgentTools, ToolOutput,
    changes::{self, to_json},
    checks::{self, Earlier},
    errors, pages,
    tool::{Outcome, Tool},
};

const IMPORT_STEP: &str = "\
Brings a STEP file in as fixed geometry that later features can cut, fillet and so on. `path` must lie inside the \
project folder. Without `part` a new part is made for it. The reply lists the new `features` and their `part`, with a \
`remark` when something in the file could not be used. The file is copied into the project, so the original may move or \
change afterwards.

Example: import_step {base_revision, path: \"vendor/motor.step\"}";

const IMPORT_KICAD: &str = "\
Brings in a project of KiCad 8, 9 or 10: the schematic with all sheets as a circuit, the board, and the symbols and \
footprints that they use. `path` names its .kicad_pro, .kicad_sch or .kicad_pcb file. Like every file that it refers \
to, it must lie inside the project folder. The files of KiCad are only read.

The reply has the new `circuit` and `board`, null where there is none, and two lists, each with its `total` and the \
`first` entries. `left_out`: what allsmith does not know, how often it is there, and where first. `differences`: where \
schematic and board contradicted each other. Footprints are now those of the board, everything else follows the \
schematic.

A .kicad_sym or .kicad_mod file gives its symbols (at most 100) or its footprint instead. They are called `Own:` and \
their name, as listed in `symbols` and `footprints`, and are used like parts of the library.

Errors: KICAD_UNREADABLE and KICAD_VERSION, with the file in the details.

Example: import_kicad {base_revision, path: \"vendor/blinker/blinker.kicad_pro\"}";

const EXPORT_FILE: &str = "\
Writes a file inside the project folder and returns its `path`. Formats: step and stl for a part or assembly, pdf for \
a drawing or circuit, dxf for a drawing, fabrication for a board: one zip file with all a manufacturer needs. The file \
name must end in .step or .stp, .stl, .pdf, .dxf, .zip or .csv to match. An existing file is only replaced with \
`overwrite` true. This does not save the project.

Format csv writes the numbers of a simulation, whose `job` is the id of the item: a line per calculated point, a \
column per curve. `curves` picks some of them, or a part.

Format kicad writes a circuit and its board, whichever you name, as a project of KiCad 10. `path` names its new folder \
and files. `left_out` lists what KiCad has no place for. A folder with files that allsmith did not write is never \
replaced.

Format jlcpcb writes a board for JLCPCB, which also solders the parts. `path` names its new folder. The user uploads \
gerbers.zip for the board, bom.csv with the parts to buy, cpl.csv with their places. Parts with `in_placement` false \
(edit_circuit) are in neither list: the user buys and solders them, see `by_hand`. Put JLCPCB's order number, such as \
C25804, in the field `LCSC Part #`. `without_number` lists components without one. Tell the user to check in JLCPCB's \
preview, before paying, that each part lies on its pads, with pin 1 and plus at their marks. The field `JLCPCB turn` \
corrects one: 0, 90, 180 or 270 degrees counterclockwise, instead of 270 for most chips, 180 for most SOT packages, \
else 0.

Tell the user which copper to order: `outer_copper` and `inner_copper` in mm, at JLCPCB in `ounces`, null if it has \
none as thick. `too_fine` lists what JLCPCB cannot make in it.

BOARD_HAS_PROBLEMS: a board or schematic with errors gives no files for making it. Correct them (get_problems). Set \
`despite_problems` only when the user wants the files anyway.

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
struct ImportKicad {
    /// The `revision` of the last result you read.
    base_revision: u64,
    path: String,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", content = "id", rename_all = "snake_case")]
enum Exported {
    Part(PartId),
    Assembly(AssemblyId),
    Drawing(DrawingId),
    Circuit(CircuitId),
    Board(BoardId),
    Simulation(JobId),
}

/// Everything that was recorded when both lists are empty.
#[derive(Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ChosenCurves {
    #[serde(default)]
    nets: Vec<NetName>,
    /// Pins such as `R1.1`.
    #[serde(default)]
    currents: Vec<String>,
    /// Leaves out what comes before this time or frequency.
    from: Option<Quantity>,
    /// Leaves out what comes after this time or frequency.
    to: Option<Quantity>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ExportFile {
    item: Exported,
    format: ExportFormat,
    path: String,
    #[serde(default)]
    overwrite: bool,
    /// For fabrication and jlcpcb.
    #[serde(default)]
    despite_problems: bool,
    /// For csv.
    #[serde(default)]
    curves: ChosenCurves,
}

pub fn tools() -> Vec<Tool> {
    vec![
        Tool::app("import_step", IMPORT_STEP, import_step).additive(),
        Tool::app("import_kicad", IMPORT_KICAD, import_kicad).additive(),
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

fn import_kicad(tools: &AgentTools, arguments: ImportKicad) -> Outcome<ToolOutput> {
    let ImportKicad { base_revision, path } = arguments;
    let (session, path) = (tools.session(), Path::new(&path));
    if is_part_file(path) {
        let imported = session.import_parts(Actor::Agent, Some(base_revision), path)?;
        let ImportedParts { outcome, symbols, footprints, left_out } = imported;
        let more = vec![
            ("symbols", json!(symbols)),
            ("footprints", json!(footprints)),
            ("left_out", pages::first_of(&left_out)?),
        ];
        return Ok(ToolOutput::Json { value: changes::describe(&session.snapshot(), &outcome, more)? });
    }
    let opened = session.open_kicad(Actor::Agent, Some(base_revision), path)?;
    let OpenedKicad { outcome, circuit, board, left_out, differences } = opened;
    let more = vec![
        ("circuit", json!(circuit)),
        ("board", json!(board)),
        ("left_out", pages::first_of(&left_out)?),
        ("differences", pages::first_of(&differences)?),
    ];
    let view = session.view();
    let mut value = changes::describe(&view.snapshot(), &outcome, more)?;
    Earlier::default().compare(&view, &outcome, &mut value)?;
    Ok(ToolOutput::Json { value })
}

fn features(snapshot: &Snapshot) -> impl Iterator<Item = (PartId, allsmith_doc_model::FeatureId)> {
    let parts = snapshot.project.parts.iter();
    parts.flat_map(|part| part.features.iter().map(|feature| (part.id, feature.id)))
}

fn export_file(tools: &AgentTools, arguments: ExportFile) -> Outcome<ToolOutput> {
    let ExportFile { item, format, path, overwrite, despite_problems, curves } = arguments;
    let (session, actor) = (tools.session(), Actor::Agent);
    let target = match item {
        Exported::Part(id) => ExportTarget::Model(ModelRef::Part(id)),
        Exported::Assembly(id) => ExportTarget::Model(ModelRef::Assembly(id)),
        Exported::Drawing(id) => ExportTarget::Drawing(id),
        Exported::Circuit(id) => ExportTarget::Circuit(id),
        Exported::Board(id) => ExportTarget::Board(id),
        Exported::Simulation(_) if format != ExportFormat::Csv => {
            return Err(errors::invalid("a simulation is only exported as csv"));
        }
        Exported::Simulation(job) => {
            let ChosenCurves { nets, currents, from, to } = curves;
            let request = TableRequest { of: simulation::recorded(nets, currents), part: simulation::part(from, to) };
            let table = tools.simulations().table(job, &request)?;
            let path = session.write_table(actor, Path::new(&path), &table, overwrite)?;
            return Ok(ToolOutput::Json { value: json!({ "path": path }) });
        }
    };
    let path = path.into();
    let written = session.export(ExportRequest { actor, target, format, path, overwrite, despite_problems })?;
    let mut value = json!({ "path": written.path });
    for (name, components) in [("unknown_heights", &written.unknown_heights), ("boxes", &written.boxes)] {
        if !components.is_empty() {
            value[name] = json!(boxed(components));
        }
    }
    if !written.left_out.is_empty() {
        value["left_out"] = pages::first_of(&written.left_out)?;
    }
    if !written.without_number.is_empty() {
        value["without_number"] = pages::first_of(&written.without_number)?;
    }
    if !written.switched_off.is_empty() {
        value["switched_off"] = pages::first_of(&written.switched_off)?;
    }
    if !written.by_hand.is_empty() {
        value["by_hand"] = pages::first_of(&written.by_hand)?;
    }
    if let Some(CopperToOrder { outer, inner }) = written.copper {
        value["outer_copper"] = json!(outer.thickness);
        if let Some(inner) = inner {
            value["inner_copper"] = json!(inner.thickness);
        }
        if format == ExportFormat::Jlcpcb {
            value["ounces"] = json!({ "outer": outer.ounces });
            if let Some(inner) = inner {
                value["ounces"]["inner"] = json!(inner.ounces);
            }
        }
    }
    let TooFine { total, worst } = written.too_fine;
    if total > 0 {
        value["too_fine"] = pages::first_of(&worst.iter().map(checks::shown).collect::<Outcome<Vec<_>>>()?)?;
        value["too_fine"]["total"] = json!(total);
    }
    Ok(ToolOutput::Json { value })
}
