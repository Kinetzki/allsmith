use allsmith_session::{ErrorCode, SessionError};

/// Runs slow work off the UI thread. A panic becomes an error, so the window stays usable.
pub async fn run<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, SessionError> + Send + 'static,
) -> Result<T, SessionError> {
    match tauri::async_runtime::spawn_blocking(work).await {
        Ok(result) => result,
        Err(cause) => {
            tracing::error!(%cause, "a background operation stopped unexpectedly");
            Err(SessionError::new(ErrorCode::Internal, "the operation stopped unexpectedly"))
        }
    }
}
