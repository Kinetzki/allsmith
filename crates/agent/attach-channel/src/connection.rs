//! The app's half of the conversation with one client.

use std::{sync::Arc, time::Duration};

use allsmith_agent_tools::{CancelFlag, ToolDispatcher, ToolError, ToolOutput};
use serde_json::Value;
use tokio::{
    io::{AsyncRead, AsyncWrite, AsyncWriteExt, split},
    net::windows::named_pipe::NamedPipeServer,
    select,
    sync::mpsc::{self, Receiver, Sender},
    task,
    time::timeout,
};

use crate::{
    frame::{self, FrameError},
    protocol::{ClientMessage, ServerMessage, VERSION},
};

const HANDSHAKE_TIME: Duration = Duration::from_secs(5);

struct Call {
    tool: String,
    arguments: Value,
    cancel: CancelFlag,
}

/// Cancels the call when the client leaves or sends another one, because nobody waits for its
/// answer then.
#[derive(Default)]
struct Awaited(CancelFlag);

impl Drop for Awaited {
    fn drop(&mut self) {
        self.0.cancel();
    }
}

/// Returns when the client leaves or sends something that makes no sense.
pub async fn serve(pipe: NamedPipeServer, tools: Arc<dyn ToolDispatcher>) {
    match converse(pipe, tools).await {
        Ok(()) | Err(FrameError::Closed) => tracing::info!("an agent disconnected"),
        Err(error) => tracing::warn!(%error, "an agent connection was closed"),
    }
}

async fn converse(mut pipe: NamedPipeServer, tools: Arc<dyn ToolDispatcher>) -> Result<(), FrameError> {
    let Ok(hello) = timeout(HANDSHAKE_TIME, frame::read_async(&mut pipe)).await else {
        return Ok(());
    };
    match hello? {
        ClientMessage::Hello { version: VERSION } => send(&mut pipe, &ServerMessage::Welcome).await?,
        _ => return send(&mut pipe, &ServerMessage::WrongVersion { supported: VERSION }).await,
    }
    tracing::info!("an agent connected");
    let (reader, writer) = split(pipe);
    let (calls, queue) = mpsc::channel(1);
    // Listening goes on while a call runs, to hear a cancel and to notice that the client has left.
    select! {
        ended = listen(reader, calls) => ended,
        ended = answer(writer, queue, tools) => ended,
    }
}

async fn listen(mut pipe: impl AsyncRead + Unpin, calls: Sender<Call>) -> Result<(), FrameError> {
    let mut awaited = Awaited::default();
    loop {
        match frame::read_async(&mut pipe).await? {
            ClientMessage::Call { tool, arguments } => {
                awaited = Awaited::default();
                if calls.send(Call { tool, arguments, cancel: awaited.0.clone() }).await.is_err() {
                    return Ok(());
                }
            }
            ClientMessage::Cancel => awaited.0.cancel(),
            ClientMessage::Hello { .. } => return Ok(()),
        }
    }
}

async fn answer(
    mut pipe: impl AsyncWrite + Unpin,
    mut calls: Receiver<Call>,
    tools: Arc<dyn ToolDispatcher>,
) -> Result<(), FrameError> {
    while let Some(call) = calls.recv().await {
        let result = run(tools.clone(), call).await;
        match send(&mut pipe, &ServerMessage::Reply { result }).await {
            Err(FrameError::TooLarge(bytes)) => {
                let result = Err(tool_error("REPLY_TOO_LARGE", &format!("the reply has {bytes} bytes, ask for less")));
                send(&mut pipe, &ServerMessage::Reply { result }).await?;
            }
            sent => sent?,
        }
    }
    Ok(())
}

async fn run(tools: Arc<dyn ToolDispatcher>, call: Call) -> Result<ToolOutput, ToolError> {
    let Call { tool, arguments, cancel } = call;
    match task::spawn_blocking(move || tools.dispatch_cancellable(&tool, arguments, &cancel)).await {
        Ok(result) => result,
        Err(error) => {
            tracing::error!(%error, "a tool call panicked");
            Err(tool_error("INTERNAL", "the tool failed unexpectedly"))
        }
    }
}

async fn send(pipe: &mut (impl AsyncWrite + Unpin), message: &ServerMessage) -> Result<(), FrameError> {
    let frame = frame::encode(message)?;
    pipe.write_all(&frame).await?;
    Ok(())
}

fn tool_error(code: &str, message: &str) -> ToolError {
    ToolError { code: code.to_owned(), message: message.to_owned(), details: Value::Null }
}
