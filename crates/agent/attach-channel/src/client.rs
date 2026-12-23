use std::{
    fs::{File, OpenOptions},
    io::{self, Write},
    os::windows::fs::OpenOptionsExt,
    path::Path,
    sync::{Mutex, PoisonError},
    thread,
    time::{Duration, Instant},
};

use allsmith_agent_tools::{CancelFlag, ToolDispatcher, ToolError, ToolOutput};
use serde_json::Value;
use windows_sys::Win32::{
    Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PIPE_BUSY},
    Storage::FileSystem::SECURITY_IDENTIFICATION,
};

use crate::{
    AttachError,
    frame::{self, FrameError},
    pipe, pipe_name,
    protocol::{ClientMessage, ServerMessage, VERSION},
};

/// The app needs a moment between two clients to offer the next pipe instance.
const BUSY_TIME: Duration = Duration::from_secs(2);
const BUSY_POLL: Duration = Duration::from_millis(20);
const REPLY_POLL: Duration = Duration::from_millis(5);

/// The MCP server's side. Once connected it never switches to another session: after the app
/// goes away every call fails with `APP_DISCONNECTED`.
pub struct AttachClient {
    /// Empty once the connection is lost.
    pipe: Mutex<Option<File>>,
}

impl AttachClient {
    pub fn connect(project_folder: &Path) -> Result<Self, AttachError> {
        let mut pipe = open(&pipe_name::for_project(project_folder)?)?;
        let hello = frame::encode(&ClientMessage::Hello { version: VERSION }).map_err(into_io)?;
        match exchange(&mut pipe, &hello, &CancelFlag::default()).map_err(into_io)? {
            ServerMessage::Welcome => Ok(Self { pipe: Mutex::new(Some(pipe)) }),
            ServerMessage::WrongVersion { supported } => {
                let message = format!("the running app speaks version {supported}, this server version {VERSION}");
                Err(io::Error::new(io::ErrorKind::Unsupported, message).into())
            }
            ServerMessage::Reply { .. } => Err(io::Error::from(io::ErrorKind::InvalidData).into()),
        }
    }
}

impl ToolDispatcher for AttachClient {
    fn dispatch_cancellable(&self, tool: &str, arguments: Value, cancel: &CancelFlag) -> Result<ToolOutput, ToolError> {
        let request = frame::encode(&ClientMessage::Call { tool: tool.to_owned(), arguments })
            .map_err(|error| tool_error("INVALID_ARGS", &format!("the arguments cannot be sent: {error}")))?;
        let mut slot = self.pipe.lock().unwrap_or_else(PoisonError::into_inner);
        let pipe = slot.as_mut().ok_or_else(disconnected)?;
        let failure = match exchange(pipe, &request, cancel) {
            Ok(ServerMessage::Reply { result }) => return result,
            Ok(_) => "unexpected message".to_owned(),
            Err(error) => error.to_string(),
        };
        tracing::warn!(failure, "the connection to the app is lost");
        *slot = None;
        Err(disconnected())
    }
}

fn exchange(pipe: &mut File, request: &[u8], cancel: &CancelFlag) -> Result<ServerMessage, FrameError> {
    pipe.write_all(request)?;
    let mut has_cancelled = false;
    // A read that waits would keep this pipe from sending the cancel.
    while !pipe::has_data(pipe)? {
        if cancel.is_cancelled() && !has_cancelled {
            pipe.write_all(&frame::encode(&ClientMessage::Cancel)?)?;
            has_cancelled = true;
        }
        thread::sleep(REPLY_POLL);
    }
    frame::read(pipe)
}

fn open(name: &str) -> Result<File, AttachError> {
    let started = Instant::now();
    let mut options = OpenOptions::new();
    // Whoever answers may learn who is calling, but cannot act in this user's name.
    options.read(true).write(true).security_qos_flags(SECURITY_IDENTIFICATION);
    loop {
        match options.open(name) {
            Ok(pipe) if pipe::is_own(&pipe)? => return Ok(pipe),
            Ok(_) => {
                tracing::warn!("another Windows user holds the app's place for this project");
                return Err(AttachError::NotListening);
            }
            Err(error) => match error.raw_os_error().map(|code| code as u32) {
                Some(ERROR_FILE_NOT_FOUND) => return Err(AttachError::NotListening),
                Some(ERROR_PIPE_BUSY) if started.elapsed() < BUSY_TIME => thread::sleep(BUSY_POLL),
                _ => return Err(error.into()),
            },
        }
    }
}

fn into_io(error: FrameError) -> io::Error {
    match error {
        FrameError::Io(error) => error,
        FrameError::Closed => io::ErrorKind::UnexpectedEof.into(),
        other => io::Error::new(io::ErrorKind::InvalidData, other),
    }
}

fn disconnected() -> ToolError {
    tool_error(
        "APP_DISCONNECTED",
        "the allsmith app was closed or agent access was switched off. Your last change may or may not have been \
         applied. Ask the user to restart this MCP server to connect again.",
    )
}

fn tool_error(code: &str, message: &str) -> ToolError {
    ToolError { code: code.to_owned(), message: message.to_owned(), details: Value::Null }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// This pipe belongs to a Windows service, and every user may open it.
    #[test]
    fn t_attach_02_a_pipe_of_another_user_is_not_taken_for_the_app() {
        let name = r"\\.\pipe\wkssvc";
        assert!(!pipe::is_own(&File::options().read(true).write(true).open(name).unwrap()).unwrap());
        assert!(matches!(open(name), Err(AttachError::NotListening)));
    }
}
