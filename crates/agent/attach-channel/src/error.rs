use thiserror::Error;

#[derive(Debug, Error)]
pub enum AttachError {
    /// No app offers this project to agents.
    #[error("no running app offers this project")]
    NotListening,
    #[error("the agent connection failed")]
    Io(#[from] std::io::Error),
}
