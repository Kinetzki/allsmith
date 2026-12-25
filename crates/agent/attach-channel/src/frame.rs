//! JSON messages behind a 4-byte little-endian length.

use std::io::{self, Read};

use serde::{Serialize, de::DeserializeOwned};
use thiserror::Error;
use tokio::io::{AsyncRead, AsyncReadExt};

pub const MAX_FRAME_BYTES: usize = 32 * 1024 * 1024;

#[derive(Debug, Error)]
pub enum FrameError {
    /// The other side closed the pipe between frames.
    #[error("the pipe is closed")]
    Closed,
    #[error("a message of {0} bytes is over the limit")]
    TooLarge(usize),
    #[error("a message could not be decoded")]
    Malformed(#[from] serde_json::Error),
    #[error(transparent)]
    Io(#[from] io::Error),
}

pub fn encode(message: &impl Serialize) -> Result<Vec<u8>, FrameError> {
    let mut frame = vec![0; 4];
    serde_json::to_writer(&mut frame, message)?;
    let length = frame.len() - 4;
    if length > MAX_FRAME_BYTES {
        return Err(FrameError::TooLarge(length));
    }
    frame[..4].copy_from_slice(&(length as u32).to_le_bytes());
    Ok(frame)
}

pub fn read<T: DeserializeOwned>(reader: &mut impl Read) -> Result<T, FrameError> {
    let mut header = [0; 4];
    match reader.read(&mut header)? {
        0 => return Err(FrameError::Closed),
        read => reader.read_exact(&mut header[read..])?,
    }
    let length = body_length(header)?;
    let mut body = Vec::new();
    reader.take(length as u64).read_to_end(&mut body)?;
    decode(&body, length)
}

pub async fn read_async<T: DeserializeOwned>(reader: &mut (impl AsyncRead + Unpin)) -> Result<T, FrameError> {
    let mut header = [0; 4];
    match reader.read(&mut header).await? {
        0 => return Err(FrameError::Closed),
        read => reader.read_exact(&mut header[read..]).await?,
    };
    let length = body_length(header)?;
    let mut body = Vec::new();
    reader.take(length as u64).read_to_end(&mut body).await?;
    decode(&body, length)
}

fn body_length(header: [u8; 4]) -> Result<usize, FrameError> {
    let length = u32::from_le_bytes(header) as usize;
    if length > MAX_FRAME_BYTES { Err(FrameError::TooLarge(length)) } else { Ok(length) }
}

fn decode<T: DeserializeOwned>(body: &[u8], length: usize) -> Result<T, FrameError> {
    if body.len() < length {
        return Err(io::Error::from(io::ErrorKind::UnexpectedEof).into());
    }
    Ok(serde_json::from_slice(body)?)
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    #[test]
    fn a_message_is_its_length_and_its_json() {
        let frame = encode(&json!({ "a": 1 })).unwrap();
        assert_eq!(frame, b"\x07\0\0\0{\"a\":1}");
        assert_eq!(read::<Value>(&mut frame.as_slice()).unwrap(), json!({ "a": 1 }));
    }

    #[test]
    fn damaged_frames_are_errors() {
        let read = |bytes: &[u8]| read::<Value>(&mut &bytes[..]);
        assert!(matches!(read(b""), Err(FrameError::Closed)));
        assert!(matches!(read(b"\x07\0"), Err(FrameError::Io(_))));
        assert!(matches!(read(b"\x07\0\0\0{"), Err(FrameError::Io(_))));
        assert!(matches!(read(b"\x02\0\0\0!!"), Err(FrameError::Malformed(_))));
        assert!(matches!(read(b"\x01\0\0\x02"), Err(FrameError::TooLarge(33_554_433))));
    }

    #[test]
    #[ignore = "slow"]
    fn a_message_over_32_mb_is_not_sent() {
        let text = "x".repeat(MAX_FRAME_BYTES - 1);
        assert!(matches!(encode(&text), Err(FrameError::TooLarge(33_554_433))));
        assert!(encode(&&text[1..]).is_ok());
    }
}
