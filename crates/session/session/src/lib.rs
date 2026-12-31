//! Owns the open project and applies every change as one undoable transaction.

mod admission;
mod api;
mod arranging;
mod assemblies;
mod board_tools;
mod boards_in_space;
mod bodies;
mod cases;
mod drafting;
mod drawings;
mod electronic_parts;
mod electronics;
mod error;
mod error_mapping;
mod exchange;
mod exploded;
mod flat_files;
mod history;
mod inserting_dxf;
mod instances;
mod kicad;
mod kicad_parts;
mod labels;
mod listeners;
mod live_kernel;
mod model;
mod moving;
mod own_library;
mod own_shapes;
mod persistence;
mod problems;
mod project_view;
mod published;
mod reservation;
mod session;
mod settler;
mod shape_files;
mod shape_loader;
mod similar_shapes;
mod simulation_models;
mod sketching;
mod solids;
mod taking_edges;
mod templates;
#[cfg(feature = "testing")]
pub mod testing;
mod transaction;
mod view_cache;
mod workshop;
mod writer;

pub use allsmith_board_tools::{AlignTo, Along, BoardFigures, BoardTool, Channel, Channels, Remark};
pub use allsmith_circuit_checker::{CableFit, CableWire, PlugPin};
pub use allsmith_circuit_drafter::{
    CircuitStep, ComponentChange, ItemName, NewComponent, NewLabel, NewReference, NewSupply, NewText, NumberOrder,
    PinName,
};
pub use allsmith_fabrication_writer::{JlcpcbKind, JlcpcbPart};
pub use allsmith_flat_files::{Kind as FlatFileKind, LeftOut as LeftOutOfFlatFile, Unit as FlatFileUnit};
pub use allsmith_flat_view::BoardView;
pub use allsmith_part_library::{LibraryError, PartSource, SimilarPart};
pub use allsmith_part_templates::{CaseChoices, CaseOpening, CasePlan, CaseSizes, NeededPart, StandardKind};
pub use allsmith_rebuilder::FeatureStatus;
pub use allsmith_sketch_tools::{SketchPlace, SketchTool};
pub use allsmith_track_tool::{Bend, TrackRequest};
pub use api::*;
pub use arranging::Arranged;
pub use board_tools::BoardWork;
pub use cases::MadeCase;
pub use electronic_parts::{ElectronicParts, new_own_parts};
pub use error::{ErrorCode, SessionError};
pub use error_mapping::while_opening;
pub use exploded::WaysApart;
pub use flat_files::{CuttingFile, CuttingRequest, FlatShape, PrintedPart, PrintingFile, PrintingRequest};
pub use inserting_dxf::{DxfDrawing, DxfInsertion, InsertDxfRequest, InsertedDxf};
pub use instances::{Exchanged, LostJoint, Repeated};
pub use kicad::{OpenedKicad, kicad_project_name};
pub use kicad_parts::{ImportedParts, is_part_file};
pub use moving::{movable, moved};
pub use own_shapes::{PlacedShape, ShapeRequest, ShapeTurn};
pub use problems::{CheckedItem, Problem, ProblemCounts, Problems};
pub use project_view::{
    Cable, KnownPlug, LARGEST_GAP, Lifted, LooseLine, MeasuredPair, MeasuredThing, MissingShape, PlugName, ProjectView,
    ShapeInSight, TrackEnd, TrackPreview, Weight,
};
pub use reservation::{Laid, Reservation};
pub use session::{Session, SessionDeps};
pub use similar_shapes::SimilarRequest;
pub use simulation_models::{
    GivenModel, LeftOutStatement, ModelInFile, ModelRequest, ModelSource, ModelsInFile, NamedPin, RefusedModel,
    StatedPins, UnmatchedPins,
};
pub use sketching::{SketchPreview, Sketched};
pub use taking_edges::{LeftOutEdge, TakenEdges};
pub use templates::MadePart;
pub use transaction::Transaction;
