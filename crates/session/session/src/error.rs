use serde::Serialize;
use serde_json::Value;
use thiserror::Error;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[ts(export)]
pub enum ErrorCode {
    InvalidArgs,
    NotFound,
    StaleRevision,
    BuildFailed,
    SketchConflict,
    JointCycle,
    RefLost,
    RefAmbiguous,
    ImportFailed,
    KicadUnreadable,
    KicadVersion,
    NothingToUndo,
    NothingToRedo,
    Cancelled,
    KernelCrash,
    KernelTimeout,
    KernelUnavailable,
    ProjectLocked,
    RecoveryPending,
    CorruptFile,
    UnsupportedSchemaVersion,
    FileTooLarge,
    SaveFailed,
    ExternalChangeConflict,
    PathOutsideProject,
    FileExists,
    ReferenceTaken,
    AmbiguousPin,
    /// Two nets with a name each would become one.
    NetsWouldJoin,
    /// Of a component that has to be unlocked first.
    Locked,
    InUse,
    LimitReached,
    /// By a track or via that is new.
    RuleBroken,
    NoOutline,
    /// They keep the factory files back.
    BoardHasProblems,
    /// The router is working on it.
    BoardBusy,
    /// One routing job runs at a time.
    RouterBusy,
    NothingToRoute,
    RouterUnavailable,
    RouterFailed,
    /// Nothing of what it wrote can be used.
    RouterBadResult,
    /// A test setup that cannot be right, or not for this circuit.
    SetupInvalid,
    /// A simulation model has something in it that allsmith does not let through, or cannot work with.
    ModelRefused,
    /// Nobody can tell which pin of a simulation model is which pin of the component.
    PinsUnmatched,
    NothingToSimulate,
    /// The simulation would take too many steps.
    TooManySteps,
    /// The simulator worked, but the circuit has no voltages that fit.
    NoSolution,
    /// Too many simulations wait already.
    SimulatorBusy,
    SimulatorUnavailable,
    SimulatorFailed,
    /// It would be lost.
    UnsavedWork,
    /// Something that only the user decides.
    NotAllowed,
    LibraryUnavailable,
    Internal,
}

/// Safe to show to users and agents. The technical cause is logged where it happens.
#[derive(Debug, Clone, PartialEq, Serialize, TS, Error)]
#[error("{message}")]
#[ts(export)]
pub struct SessionError {
    pub code: ErrorCode,
    pub message: String,
    /// Specifics such as the current revision or the conflicting constraints.
    #[ts(type = "unknown")]
    pub details: Value,
}

impl SessionError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self { code, message: message.into(), details: Value::Null }
    }

    pub fn with_details(mut self, details: Value) -> Self {
        self.details = details;
        self
    }
}
