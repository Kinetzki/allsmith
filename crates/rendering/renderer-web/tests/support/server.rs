//! A server for one test page, reachable only from this machine.

use std::{
    io::{self, BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use serde_json::Value;

/// What the page can fetch as `/scene/<name>`.
pub type Scene = (&'static str, Vec<u8>);

pub struct PageServer<'a> {
    listener: TcpListener,
    wasm: PathBuf,
    scenes: &'a [Scene],
}

struct Request {
    path: String,
    body: Vec<u8>,
}

impl<'a> PageServer<'a> {
    pub fn start(wasm: PathBuf, scenes: &'a [Scene]) -> io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        listener.set_nonblocking(true)?;
        Ok(Self { listener, wasm, scenes })
    }

    pub fn url(&self) -> io::Result<String> {
        Ok(format!("http://{}", self.listener.local_addr()?))
    }

    /// Serves the page until it posts its result.
    pub fn wait_for_result(&self, limit: Duration) -> io::Result<Value> {
        let deadline = Instant::now() + limit;
        while Instant::now() < deadline {
            match self.listener.accept() {
                Ok((stream, _)) => {
                    if let Some(result) = self.answer(stream)? {
                        return Ok(result);
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(5)),
                Err(error) => return Err(error),
            }
        }
        Err(io::Error::new(io::ErrorKind::TimedOut, "the page sent no result"))
    }

    fn answer(&self, mut stream: TcpStream) -> io::Result<Option<Value>> {
        stream.set_nonblocking(false)?;
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        // Browsers open spare connections and never use them.
        let Ok(request) = read_request(&stream) else { return Ok(None) };
        let path = request.path.split('?').next().unwrap_or_default();
        if path == "/result" {
            respond(&mut stream, "200 OK", "text/plain", b"")?;
            return Ok(Some(serde_json::from_slice(&request.body)?));
        }
        let page = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/page");
        let content = match path.rsplit_once('/') {
            Some(("", "")) => std::fs::read(page.join("index.html")),
            Some(("/page", name)) => std::fs::read(page.join(name)),
            Some(("/wasm", name)) => std::fs::read(self.wasm.join(name)),
            Some(("/scene", name)) => {
                let scene = self.scenes.iter().find(|(known, _)| *known == name);
                scene.map(|(_, bytes)| bytes.clone()).ok_or(io::ErrorKind::NotFound.into())
            }
            _ => Err(io::ErrorKind::NotFound.into()),
        };
        match content {
            Ok(bytes) => respond(&mut stream, "200 OK", media_type(path), &bytes)?,
            Err(_) => respond(&mut stream, "404 Not Found", "text/plain", b"")?,
        }
        Ok(None)
    }
}

fn read_request(stream: &TcpStream) -> io::Result<Request> {
    let mut reader = BufReader::new(stream);
    let mut first = String::new();
    reader.read_line(&mut first)?;
    let path = first.split(' ').nth(1).ok_or(io::ErrorKind::InvalidData)?.to_owned();
    let mut length = 0;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line)?;
        match line.trim_end().split_once(':') {
            Some((name, value)) if name.eq_ignore_ascii_case("content-length") => {
                length = value.trim().parse().map_err(|_| io::ErrorKind::InvalidData)?;
            }
            Some(_) => {}
            None => break,
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    Ok(Request { path, body })
}

fn respond(stream: &mut TcpStream, status: &str, media_type: &str, body: &[u8]) -> io::Result<()> {
    let length = body.len();
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {media_type}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(body)
}

fn media_type(path: &str) -> &'static str {
    match path.rsplit_once('.') {
        Some((_, "js")) => "text/javascript",
        Some((_, "wasm")) => "application/wasm",
        _ if path == "/" => "text/html",
        _ => "application/octet-stream",
    }
}
