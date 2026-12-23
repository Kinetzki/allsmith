//! Makes sure that input which is not JSON gets an answer.
//!
//! The protocol library skips such lines without a word, and a client would wait for its reply
//! for ever. It does answer JSON that is no message, so that is what it gets instead.

use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};

/// The library refuses longer lines on its own. They pass through in pieces, never held whole.
const LINE_BYTES: u64 = 16 * 1024 * 1024;
const NO_MESSAGE: &[u8] = b"{}\n";
const BYTE_ORDER_MARK: &[u8] = b"\xef\xbb\xbf";

/// Copies lines until the client hangs up.
pub async fn forward(client: impl AsyncRead + Unpin, mut library: impl AsyncWrite + Unpin) -> std::io::Result<()> {
    let mut client = BufReader::new(client);
    let mut line = Vec::new();
    loop {
        line.clear();
        if (&mut client).take(LINE_BYTES).read_until(b'\n', &mut line).await? == 0 {
            return Ok(());
        }
        let is_whole = line.ends_with(b"\n");
        library.write_all(if is_whole && !is_json_or_blank(&line) { NO_MESSAGE } else { &line }).await?;
    }
}

fn is_json_or_blank(line: &[u8]) -> bool {
    let line = line.strip_prefix(BYTE_ORDER_MARK).unwrap_or(line);
    // Read in full, as the library does. A check of the syntax alone lets more pass, such as 1e999.
    line.trim_ascii().is_empty() || serde_json::from_slice::<Value>(line).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t_mcp_05_only_lines_that_are_not_json_are_replaced() {
        let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
        let deep = format!("{}1{}\n", "[".repeat(200), "]".repeat(200));
        let cases: [(&[u8], &[u8]); 9] = [
            (b"{\"a\":1}\n", b"{\"a\":1}\n"),
            (b"{ broken\n[1]\r\n", b"{}\n[1]\r\n"),
            (b"\r\n\n", b"\r\n\n"),
            (b"\xef\xbb\xbf{\"a\":1}\n", b"\xef\xbb\xbf{\"a\":1}\n"),
            (b"{\"a\":1}\n{ cut off", b"{\"a\":1}\n{ cut off"),
            (b"{\"a\":\"\\ud800\"}\n", NO_MESSAGE),
            (b"{\"a\":1e999}\n", NO_MESSAGE),
            (b"{\"a\":\"\xff\"}\n", NO_MESSAGE),
            (deep.as_bytes(), NO_MESSAGE),
        ];
        for (given, passed) in cases {
            let mut out = Vec::new();
            runtime.block_on(forward(given, &mut out)).unwrap();
            assert_eq!(out, passed, "{}", String::from_utf8_lossy(given));
        }
    }
}
