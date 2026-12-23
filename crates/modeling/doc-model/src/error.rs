use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum DocError {
    /// `field` is a path such as `feature.kind.radius`.
    #[error("invalid value for {field}: {reason}")]
    InvalidArgs { field: String, reason: String },
    #[error("{what} {id} does not exist")]
    NotFound { what: &'static str, id: String },
    #[error("{file} is damaged: {reason}")]
    CorruptFile { file: String, reason: String },
    #[error("the project uses format version {found}, but this app supports up to {supported}")]
    UnsupportedSchemaVersion { found: u32, supported: u32 },
}
