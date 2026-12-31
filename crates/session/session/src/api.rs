//! The data that goes in and out of a session.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    sync::Arc,
};

use allsmith_board_tools::BoardTool;
use allsmith_circuit_drafter::CircuitStep;
use allsmith_doc_model::{
    AssemblyId, BoardId, BodyId, CircuitId, Command, ComponentId, DrawingId, EntityId, FeatureId, FootprintId,
    InstanceId, JointId, Member, ModelRef, PageId, PartId, Point2, Point3, Project, ShapeRef, SimulationModelId,
    SketchEdit, SymbolId, Transform,
};
use allsmith_electronics_model::{Length, LibraryRef, Motion, Turn};
use allsmith_flat_view::BoardView;
use allsmith_kernel_proto::SketchPlane;
use allsmith_kicad_format::LeftOut;
use allsmith_part_templates::{CaseChoices, StandardKind};
use allsmith_rebuilder::{FeatureFailure, FeatureStatus};
use allsmith_sketch_tools::SketchTool;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::Problem;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Actor {
    User,
    Agent,
}

/// Decides when changes reach the disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostMode {
    /// Changes stay unsaved, and journaled, until `save`.
    App,
    /// Every successful change is saved before it is reported.
    Headless,
}

#[derive(Debug, Clone)]
pub struct ChangeRequest {
    pub actor: Actor,
    /// The revision the caller last read. Required for agents.
    pub base_revision: Option<u64>,
    /// All apply, or none do.
    pub commands: Vec<Command>,
    /// Shown in the undo history. Derived from the commands when left out.
    pub label: Option<String>,
}

/// A change to a schematic in the words of people, who know references and names of parts and pins, not ids.
#[derive(Debug, Clone)]
pub struct DraftRequest {
    pub actor: Actor,
    /// The revision the caller last read. Required for agents.
    pub base_revision: Option<u64>,
    pub circuit: CircuitId,
    /// All apply, or none do.
    pub steps: Vec<CircuitStep>,
    /// Shown in the undo history. "Edit circuit" when left out.
    pub label: Option<String>,
}

/// Moves things on a board together.
#[derive(Debug, Clone)]
pub struct MoveRequest {
    pub actor: Actor,
    /// The revision the caller last read. Required for agents.
    pub base_revision: Option<u64>,
    pub board: BoardId,
    /// Components, loose footprints, areas, texts and drawings, by the names that scenes give them. For an agent also
    /// tracks and vias.
    pub items: Vec<String>,
    pub motion: Motion,
    /// Shown in the undo history. "Move on board" when left out.
    pub label: Option<String>,
}

/// Asks for places for the components of a board.
#[derive(Debug, Clone)]
pub struct ArrangeRequest {
    pub actor: Actor,
    /// The revision the caller last read. Required for agents.
    pub base_revision: Option<u64>,
    pub board: BoardId,
    /// Those without a place when none are chosen. Locked ones stay where they are in any case.
    pub components: Option<BTreeSet<ComponentId>>,
}

/// Does something on a board with a tool (D146).
#[derive(Debug, Clone)]
pub struct BoardToolRequest {
    pub actor: Actor,
    /// The revision the caller last read. Required for agents.
    pub base_revision: Option<u64>,
    pub board: BoardId,
    pub tool: BoardTool,
}

/// Draws or changes something in a sketch with a tool (D146).
#[derive(Debug, Clone)]
pub struct SketchToolRequest {
    pub actor: Actor,
    /// The revision the caller last read. Required for agents.
    pub base_revision: Option<u64>,
    pub part: PartId,
    pub sketch: FeatureId,
    /// Come first and in the same step, such as points for the tool to go around.
    pub points: Vec<SketchEdit>,
    pub tool: SketchTool,
}

/// Takes edges of the body over into a sketch, as curves that follow them (D147).
#[derive(Debug, Clone)]
pub struct TakeEdgesRequest {
    pub actor: Actor,
    /// The revision the caller last read. Required for agents.
    pub base_revision: Option<u64>,
    pub part: PartId,
    pub sketch: FeatureId,
    /// Edges, or faces for all of their edges. They have to be there before the sketch.
    pub shapes: Vec<ShapeRef>,
    pub construction: bool,
}

/// Adds a standard part such as a screw, or finds the one that is there (D149).
#[derive(Debug, Clone)]
pub struct StandardPartRequest {
    pub actor: Actor,
    /// The revision the caller last read. Required for agents.
    pub base_revision: Option<u64>,
    pub kind: StandardKind,
    /// Such as `M3`.
    pub size: String,
    /// Only for kinds that are made in several lengths.
    pub length: Option<f64>,
}

/// Makes a case around a board, its lid, and an assembly in which all three stand (D156).
#[derive(Debug, Clone)]
pub struct CaseRequest {
    pub actor: Actor,
    /// The revision the caller last read. Required for agents.
    pub base_revision: Option<u64>,
    pub board: BoardId,
    pub choices: CaseChoices,
}

/// Puts another part in the place of one (D153).
#[derive(Debug, Clone)]
pub struct ExchangeRequest {
    pub actor: Actor,
    /// The revision the caller last read. Required for agents.
    pub base_revision: Option<u64>,
    pub assembly: AssemblyId,
    pub instances: Vec<InstanceId>,
    pub part: PartId,
}

/// Adds instances at more places like that of one.
#[derive(Debug, Clone)]
pub struct RepeatRequest {
    pub actor: Actor,
    /// The revision the caller last read. Required for agents.
    pub base_revision: Option<u64>,
    pub assembly: AssemblyId,
    pub repetition: Repetition,
}

/// Which instance is repeated, and where. Each new one is held by a joint like that of the first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Repetition {
    pub instance: InstanceId,
    /// Only needed when several joints hold it.
    #[serde(default)]
    #[ts(optional)]
    pub joint: Option<JointId>,
    /// Faces or edges of what holds it. When left out, all round ones with the same radius and direction, at the same
    /// level (A757).
    #[serde(default)]
    #[ts(optional)]
    pub places: Option<Vec<ShapeRef>>,
    /// Also on all other instances of what holds it, there with the place of the first one too.
    #[serde(default)]
    pub on_every_copy: bool,
}

/// How a part of the library is to be shown. It is placed at (0, 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartPicture {
    /// `unit` counts from 1.
    Symbol {
        unit: u16,
        turn: Turn,
        mirrored: bool,
    },
    Footprint,
}

/// A part as the project has it, which can differ from the library's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum ProjectPart {
    Symbol {
        symbol: SymbolId,
    },
    Footprint {
        footprint: FootprintId,
    },
    /// Its symbol with its value, its footprint and its simulation model.
    Component {
        circuit: CircuitId,
        component: ComponentId,
    },
}

/// What has gone into the user's own library.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct AddedParts {
    /// The part, and after it the footprint that it took along.
    pub names: Vec<LibraryRef>,
    /// The name of the simulation model that it took along (D78).
    pub simulation_model: Option<String>,
    /// It took none along, because the components with this symbol have different ones.
    pub models_differ: bool,
    /// It took none along, because the model was chosen for a value that the part no longer has (A457).
    pub model_of_old_value: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ChangeOutcome {
    #[ts(type = "number")]
    pub revision: u64,
    pub changed: Vec<ChangedItem>,
    /// Every feature that is broken after this change, including earlier breakage.
    pub failures: Vec<FeatureFailure>,
    pub skipped: Vec<FeatureId>,
    pub warnings: Vec<Warning>,
    /// Simulation models of a library that cannot be used. Their parts have come without one.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<LeftOut>>")]
    pub left_out: Vec<LeftOut>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(tag = "type", content = "id", rename_all = "snake_case")]
#[ts(export)]
pub enum ChangedItem {
    Project,
    Part(PartId),
    Assembly(AssemblyId),
    Drawing(DrawingId),
    /// Also when only its nets changed.
    Circuit(CircuitId),
    /// Also when only its circuit changed what lies on it.
    Board(BoardId),
    Symbol(SymbolId),
    Footprint(FootprintId),
    SimulationModel(SimulationModelId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[ts(export)]
pub enum Warning {
    /// The change applied, but unsaved work could not be journaled.
    RecoveryUnavailable,
}

/// Unsaved work that an earlier run left behind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "desktop/")]
pub enum Recovery {
    None,
    /// To be restored or discarded before anything else changes.
    Available,
    /// It cannot be read. Work goes on without a journal, and only the user may discard it.
    Damaged,
}

/// What to do with the unsaved work that an earlier run left behind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "desktop/")]
pub enum RecoveryAnswer {
    Discard,
    /// Fails when another program changed project files since the work was recorded.
    Restore,
    /// Restores even then. A file that the work touched takes its version, all others stay as they are on disk.
    RestoreOverChanges,
}

/// A consistent, immutable view of the project at one revision.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct Snapshot {
    #[ts(type = "number")]
    pub revision: u64,
    pub dirty: bool,
    /// Some of the unsaved work could not be journaled, so a crash would lose it.
    pub unprotected: bool,
    pub project: Arc<Project>,
    pub parts: BTreeMap<PartId, PartState>,
    pub assemblies: BTreeMap<AssemblyId, AssemblyState>,
    /// Labels of the steps that undo and redo would affect.
    pub undo: Option<HistoryStep>,
    pub redo: Option<HistoryStep>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct HistoryStep {
    pub label: String,
    pub actor: Actor,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct PartState {
    pub features: BTreeMap<FeatureId, FeatureStatus>,
    pub bodies: Vec<BodyId>,
    /// Solved positions, which can differ from the drawn ones in the document.
    pub sketch_points: BTreeMap<FeatureId, BTreeMap<EntityId, Point2>>,
    pub sketch_radii: BTreeMap<FeatureId, BTreeMap<EntityId, f64>>,
    /// Where each sketch that built lies. A sketch on a face stays where the face was at that
    /// step, whatever later steps do to it.
    pub sketch_planes: BTreeMap<FeatureId, SketchPlane>,
    /// Curves that can no longer follow the edges they were taken from.
    pub strays: BTreeMap<FeatureId, Vec<EntityId>>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct AssemblyState {
    pub placements: BTreeMap<InstanceId, Transform>,
    pub broken_joints: BTreeMap<JointId, String>,
    /// Instances whose part or board was deleted.
    pub missing_parts: Vec<InstanceId>,
    /// Instances of boards that cannot be shown, and why.
    pub without_body: BTreeMap<InstanceId, String>,
}

/// What a check found in an assembly.
#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct InterferenceReport {
    pub overlaps: Vec<Interference>,
    /// What comes closer to each other than was asked for without touching, closest first.
    pub too_close: Vec<TooClose>,
    /// Components of boards that were not compared, because nobody has entered how high they are (D47).
    pub unknown_heights: Vec<BoxedComponent>,
    /// Components that were compared with the 3D shape of a similar part, which can be lower or higher (A570).
    pub uncertain_heights: Vec<BoxedComponent>,
    /// Components that were compared as boxes as high as somebody entered, because their 3D shapes are not loaded.
    pub boxes: Vec<BoxedComponent>,
    /// Boards that were not compared, because they have no body, and why.
    pub without_body: BTreeMap<InstanceId, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct Interference {
    pub a: InstanceId,
    /// What lies on the board, unless it is the board itself or a part.
    pub a_component: Option<ComponentName>,
    pub b: InstanceId,
    pub b_component: Option<ComponentName>,
    /// Cubic millimetres.
    pub volume: f64,
}

/// Two things of an assembly with little space between them.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct TooClose {
    pub a: InstanceId,
    pub a_component: Option<ComponentName>,
    pub b: InstanceId,
    pub b_component: Option<ComponentName>,
    /// Millimetres.
    pub distance: f64,
    /// Where they are closest, in the assembly: first on `a`, then on `b`.
    pub points: [Point3; 2],
}

/// Something that lies on a board.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, TS)]
#[ts(export)]
pub struct ComponentName {
    /// As scenes call it.
    pub item: String,
    pub reference: String,
}

/// A component on a board without a 3D shape of its own. A simple body stands in for it, or a similar part.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct BoxedComponent {
    /// Where the board stands. Nothing for a board by itself.
    pub instance: Option<InstanceId>,
    pub component: ComponentName,
    pub reason: String,
    /// Whether the body is there only until the 3D shape has been read.
    pub is_loading: bool,
    /// Whether somebody has entered how high the component is.
    pub is_height_known: bool,
    /// If nobody has entered a height, that of the body: most parts of this kind are as high (A572), or the similar
    /// part is.
    pub usual_height: Option<Length>,
    /// Whether the 3D shape of a similar part stands in for it (R83).
    pub is_similar: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema, TS)]
#[ts(export)]
pub struct BomRow {
    /// Also stands in the circles and in the parts list of a drawing.
    pub number: u32,
    /// A board is one row, with everything on it (A140).
    #[serde(flatten)]
    pub member: Member,
    pub name: String,
    pub quantity: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ExportFormat {
    Step,
    Stl,
    Pdf,
    Dxf,
    /// One zip file with everything a manufacturer of boards needs.
    Fabrication,
    /// A new folder with the files that JLCPCB asks for, to make a board and solder its parts.
    Jlcpcb,
    /// A new folder with a project of KiCad 10.
    Kicad,
    /// The numbers of a simulation. Those who have simulated know them, so they write it with `write_table`.
    Csv,
    /// A flat face of a part or a sketch at its true size, as DXF for a laser cutter.
    Cutting,
    /// Parts for a 3D printer, each of them with its name.
    #[serde(rename = "3mf")]
    ThreeMf,
}

/// STEP and STL take a model, PDF a drawing or a circuit, DXF a drawing, fabrication files and those for JLCPCB a board. A
/// project of KiCad gets the circuit and its board, whichever of them is named. None of them has a table. Cutting files
/// and 3MF have requests of their own.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", content = "id", rename_all = "snake_case")]
#[ts(export)]
pub enum ExportTarget {
    Model(ModelRef),
    Drawing(DrawingId),
    Circuit(CircuitId),
    Board(BoardId),
}

#[derive(Debug, Clone)]
pub struct ExportRequest {
    /// Agents may write only inside the project folder.
    pub actor: Actor,
    pub target: ExportTarget,
    pub format: ExportFormat,
    pub path: PathBuf,
    pub overwrite: bool,
    /// Writes the files for making a board although it has errors (D49).
    pub despite_problems: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct Exported {
    pub path: PathBuf,
    /// Components of boards that are not in the file, because nobody has entered how high they are.
    pub unknown_heights: Vec<BoxedComponent>,
    /// Components that are in it as boxes, because their 3D shapes are not loaded.
    pub boxes: Vec<BoxedComponent>,
    /// What KiCad has no place for.
    pub left_out: Vec<LeftOut>,
    /// References of the components whose part has to be chosen at JLCPCB, because they have no order number.
    pub without_number: Vec<String>,
    /// Of the parts in files for JLCPCB that the user buys and solders, because they are not in the placement list.
    pub by_hand: Vec<String>,
    /// Of a board in files for a manufacturer.
    pub copper: Option<CopperToOrder>,
    /// On a board in files for JLCPCB.
    pub too_fine: TooFine,
    /// Of the parts in the file. It is without them, and without what needs them (A722).
    pub switched_off: Vec<SwitchedOff>,
}

/// A feature that is kept in a part without being built.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct SwitchedOff {
    /// What the part is called.
    pub part: String,
    pub feature: String,
}

/// The thickness of copper is chosen on the order, whatever the files say (D123).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct CopperToOrder {
    pub outer: OrderedCopper,
    /// On boards with more than two layers.
    pub inner: Option<OrderedCopper>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct OrderedCopper {
    /// What the board asks for.
    pub thickness: Length,
    /// What to choose at JLCPCB, in oz/ft². None in other files, and when JLCPCB has nothing as thick.
    pub ounces: Option<f64>,
}

/// Tracks and gaps that a manufacturer cannot make as fine in copper of this thickness (D124).
#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct TooFine {
    #[ts(type = "number")]
    pub total: usize,
    /// So few that they can be read. The worst comes first.
    pub worst: Vec<Problem>,
}

/// What a flat picture shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum SceneRequest {
    Page { circuit: CircuitId, page: PageId },
    Board { board: BoardId, view: BoardView },
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum SessionEvent {
    Changed {
        #[ts(type = "number")]
        revision: u64,
        actor: Actor,
        label: String,
        changed: Vec<ChangedItem>,
    },
    Saved {
        #[ts(type = "number")]
        revision: u64,
    },
    /// Copper areas and problems of a board belong to this revision now. Until then they were those of an earlier one.
    Settled {
        #[ts(type = "number")]
        revision: u64,
        board: BoardId,
    },
    /// These boards look different in 3D now, by themselves and in assemblies. That is no change of the project.
    ShapesLoaded {
        boards: Vec<BoardId>,
    },
    /// Edits by others wait while a transaction runs.
    TransactionStarted {
        actor: Actor,
        label: String,
    },
    TransactionEnded,
}
