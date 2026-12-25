use thiserror::Error;

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("the project is open in another program")]
    Locked,
    #[error("{path} is damaged: {reason}")]
    Corrupt { path: String, reason: String },
    #[error("{path} is over the size limit")]
    TooLarge { path: String },
    #[error("the project files changed outside this program: {}", paths.join(", "))]
    ExternalChange { paths: Vec<String> },
    /// Also covers the project's own files, which an export may not replace.
    #[error("{path} is outside the part of the project folder that imports and exports may use")]
    OutsideProject { path: String },
    #[error("{path} already exists")]
    AlreadyExists { path: String },
    /// An exported folder is only replaced as long as nothing else has written into it.
    #[error("{path} is not replaced, because other programs have written files in it, such as {}", files.join(", "))]
    ForeignFiles { path: String, files: Vec<String> },
    #[error("could not access {path}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
}
