use std::sync::Arc;

use allsmith_electronics_model::{
    Board, BoardEdit, Circuit, CircuitEdit, Footprint, FootprintEdit, SimulationModel, Symbol, SymbolEdit,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    AssemblyId, BoardId, CircuitId, Color, Dimension, DimensionId, DisplayUnits, DrawingId, DrawingView, Feature,
    FeatureId, FeatureKind, FootprintId, Formulas, Instance, InstanceId, Joint, JointId, Material, Note, NoteId,
    NumberEdit, PartId, Sheet, SimulationModelId, SketchEdit, SymbolId, TitleBlock, Transform, ViewId,
};

/// What people export several of at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", content = "id", rename_all = "snake_case")]
#[ts(export)]
pub enum ExportItem {
    Part(PartId),
    Board(BoardId),
}

/// Every change to a project. Ids left out by the caller are generated while deserializing,
/// so replaying a stored command always recreates the same ids.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum Command {
    RenameProject {
        name: String,
    },
    SetUnits {
        units: DisplayUnits,
    },
    /// Applies the edits in order as one change. Everything that uses the numbers follows.
    EditNumbers {
        edits: Vec<NumberEdit>,
    },

    AddPart {
        #[serde(default = "PartId::new")]
        id: PartId,
        name: String,
    },
    RenamePart {
        part: PartId,
        name: String,
    },
    DeletePart {
        part: PartId,
    },
    /// Makes the same part again, right behind the first one and with ids of its own.
    DuplicatePart {
        part: PartId,
        /// Of the copy.
        #[serde(default = "PartId::new")]
        id: PartId,
        /// Made up from the name of the part when empty.
        #[serde(default)]
        name: String,
    },
    /// Sets both. Without a color the part is grey, and without a material it has no weight.
    SetPartLook {
        part: PartId,
        #[serde(default)]
        color: Option<Color>,
        #[serde(default)]
        material: Option<Material>,
    },
    /// Says which of these get a file when several are exported at once. All others keep their choice.
    ChooseForExport {
        items: Vec<ExportItem>,
        chosen: bool,
    },

    AddFeature {
        part: PartId,
        feature: Feature,
        /// Inserts after this feature. Appends when left out.
        #[serde(default)]
        after: Option<FeatureId>,
    },
    /// Replaces all parameters. The feature type cannot change.
    EditFeature {
        part: PartId,
        feature: FeatureId,
        kind: FeatureKind,
        /// All its formulas from now on. When left out, one stays as long as its number is the same (A706).
        #[serde(default)]
        #[ts(optional)]
        formulas: Option<Formulas>,
    },
    RenameFeature {
        part: PartId,
        feature: FeatureId,
        name: String,
    },
    DeleteFeature {
        part: PartId,
        feature: FeatureId,
    },
    SwitchFeature {
        part: PartId,
        feature: FeatureId,
        off: bool,
    },
    /// Refused across a feature that it needs or that needs it (A723).
    MoveFeature {
        part: PartId,
        feature: FeatureId,
        /// Moves it to the end when left out.
        #[serde(default)]
        before: Option<FeatureId>,
    },
    /// Applies the edits in order as one change.
    EditSketch {
        part: PartId,
        sketch: FeatureId,
        edits: Vec<SketchEdit>,
    },

    AddAssembly {
        #[serde(default = "AssemblyId::new")]
        id: AssemblyId,
        name: String,
    },
    RenameAssembly {
        assembly: AssemblyId,
        name: String,
    },
    DeleteAssembly {
        assembly: AssemblyId,
    },
    AddInstance {
        assembly: AssemblyId,
        instance: Instance,
    },
    /// Also removes the instance's joints.
    DeleteInstance {
        assembly: AssemblyId,
        instance: InstanceId,
    },
    PlaceInstance {
        assembly: AssemblyId,
        instance: InstanceId,
        placement: Transform,
        grounded: bool,
    },
    /// Puts another part in the place of one. The joints of the instance keep the faces and edges that they had, and
    /// break where the new part does not have those.
    ExchangePart {
        assembly: AssemblyId,
        instance: InstanceId,
        part: PartId,
    },
    AddJoint {
        assembly: AssemblyId,
        joint: Joint,
    },
    /// Replaces the joint with the same id.
    EditJoint {
        assembly: AssemblyId,
        joint: Joint,
    },
    DeleteJoint {
        assembly: AssemblyId,
        joint: JointId,
    },

    AddDrawing {
        #[serde(default = "DrawingId::new")]
        id: DrawingId,
        name: String,
        #[serde(default)]
        sheet: Sheet,
    },
    RenameDrawing {
        drawing: DrawingId,
        name: String,
    },
    DeleteDrawing {
        drawing: DrawingId,
    },
    SetSheet {
        drawing: DrawingId,
        sheet: Sheet,
    },
    SetTitleBlock {
        drawing: DrawingId,
        title_block: TitleBlock,
    },
    AddView {
        drawing: DrawingId,
        view: DrawingView,
    },
    /// Replaces the view with the same id. Views projected from it move along with it.
    EditView {
        drawing: DrawingId,
        view: DrawingView,
    },
    /// Also removes the view's dimensions and notes and the views projected from it.
    DeleteView {
        drawing: DrawingId,
        view: ViewId,
    },
    AddDimension {
        drawing: DrawingId,
        dimension: Dimension,
    },
    /// Replaces the dimension with the same id.
    EditDimension {
        drawing: DrawingId,
        dimension: Dimension,
    },
    DeleteDimension {
        drawing: DrawingId,
        dimension: DimensionId,
    },
    AddNote {
        drawing: DrawingId,
        note: Note,
    },
    /// Replaces the note with the same id.
    EditNote {
        drawing: DrawingId,
        note: Note,
    },
    DeleteNote {
        drawing: DrawingId,
        note: NoteId,
    },
    SetPartsList {
        drawing: DrawingId,
        shown: bool,
    },

    AddCircuit {
        circuit: Arc<Circuit>,
    },
    RenameCircuit {
        circuit: CircuitId,
        name: String,
    },
    /// Also deletes its board (A115).
    DeleteCircuit {
        circuit: CircuitId,
    },
    /// Applies the edits in order as one change.
    EditCircuit {
        circuit: CircuitId,
        edits: Vec<CircuitEdit>,
    },

    AddBoard {
        board: Arc<Board>,
    },
    RenameBoard {
        board: BoardId,
        name: String,
    },
    DeleteBoard {
        board: BoardId,
    },
    /// Applies the edits in order as one change.
    EditBoard {
        board: BoardId,
        edits: Vec<BoardEdit>,
    },

    AddSymbol {
        symbol: Arc<Symbol>,
    },
    /// Corrects the project's copy. Every component with it follows.
    EditSymbol {
        symbol: SymbolId,
        edits: Vec<SymbolEdit>,
    },
    DeleteSymbol {
        symbol: SymbolId,
    },
    AddFootprint {
        footprint: Arc<Footprint>,
    },
    /// Corrects the project's copy. Every component with it follows.
    EditFootprint {
        footprint: FootprintId,
        edits: Vec<FootprintEdit>,
    },
    DeleteFootprint {
        footprint: FootprintId,
    },

    AddSimulationModel {
        simulation_model: Arc<SimulationModel>,
    },
    RenameSimulationModel {
        simulation_model: SimulationModelId,
        name: String,
    },
    DeleteSimulationModel {
        simulation_model: SimulationModelId,
    },
}
