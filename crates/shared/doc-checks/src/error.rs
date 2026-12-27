use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum DocError {
    /// `field` is a path such as `feature.kind.radius`.
    #[error("invalid value for {field}: {reason}")]
    InvalidArgs { field: String, reason: String },
    /// The same, of something that stands around a circuit while it is simulated.
    #[error("invalid value for {field}: {reason}")]
    SetupInvalid { field: String, reason: String },
    #[error("{what} {id} does not exist")]
    NotFound { what: &'static str, id: String },
    #[error("the reference {reference} is already in use")]
    ReferenceTaken { reference: String },
    #[error("{reference} is locked")]
    Locked { reference: String },
    /// A net has one name (A118).
    #[error(
        "this would join the nets {} and {}. Rename one of them in the same change to say which name stays",
        names[0], names[1]
    )]
    NetsWouldJoin { names: [String; 2] },
    /// `by` names the users, such as `R1`.
    #[error("the {what} is still used by {}", by.join(", "))]
    InUse { what: &'static str, by: Vec<String> },
    #[error("there can be at most {limit} {what}")]
    LimitReached { what: &'static str, limit: usize },
    #[error("{file} is damaged: {reason}")]
    CorruptFile { file: String, reason: String },
    #[error("the project uses format version {found}, but this app supports up to {supported}")]
    UnsupportedSchemaVersion { found: u32, supported: u32 },
}
