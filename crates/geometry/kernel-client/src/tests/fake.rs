//! Workers that talk through in-memory pipes and misbehave on demand.

use std::{
    collections::VecDeque,
    io::{self, Read, Write},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::Duration,
};

use allsmith_kernel_proto::{
    FrameError, KernelRequest, KernelResponse, MAX_FRAME_BYTES, RequestFrame, ResponseFrame, read_frame, write_frame,
};

use crate::{
    KernelClient,
    connection::{Launch, Launched, Worker},
};

pub const LONG: Duration = Duration::from_secs(20);

/// How a fake worker treats every request but the ping that greets it.
#[derive(Clone, Copy)]
pub enum Mood {
    /// Answers `Topology` requests with the state id as a file, so replies can be told apart.
    Good,
    /// With this exit code.
    Exits(i32),
    DiesWhileAnswering,
    StopsReading,
    Hangs,
    AnswersWithWrongId,
    AnswersTooMuch,
    AnswersNonsense,
    ExitsAfterOneAnswer,
    /// Does not even answer the ping.
    BrokenAtStart,
}

#[derive(Default)]
pub struct Log {
    pub launched: AtomicUsize,
    pub stopped: AtomicUsize,
    /// Workers that ended by themselves.
    pub ended: AtomicUsize,
    /// Requests being worked on, and whether there was ever more than one.
    busy: AtomicUsize,
    pub has_overlapped: AtomicBool,
}

struct FakeProgram {
    moods: Mutex<VecDeque<Option<Mood>>>,
    log: Arc<Log>,
}

/// Each start takes the next mood. `None` is a program that cannot be launched.
pub fn client(moods: &[Option<Mood>], timeout: Duration) -> (KernelClient, Arc<Log>) {
    let log = Arc::new(Log::default());
    let program = FakeProgram { moods: Mutex::new(moods.iter().copied().collect()), log: log.clone() };
    (KernelClient::launching(Box::new(program), timeout), log)
}

impl Launch for FakeProgram {
    fn launch(&mut self) -> io::Result<Launched> {
        self.log.launched.fetch_add(1, Ordering::SeqCst);
        let mood = self.moods.lock().unwrap().pop_front().expect("no more starts were expected");
        let mood = mood.ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
        let (input, requests) = pipe();
        let (answers, output) = pipe();
        let is_running = Arc::new(AtomicBool::new(true));
        let exit_code = if let Mood::Exits(code) = mood { code } else { 1 };
        let (running, log) = (is_running.clone(), self.log.clone());
        thread::spawn(move || {
            live(mood, requests, answers, &log);
            running.store(false, Ordering::SeqCst);
            log.ended.fetch_add(1, Ordering::SeqCst);
        });
        let worker = Box::new(FakeWorker { is_running, exit_code, log: self.log.clone() });
        Ok(Launched { worker, input: Box::new(input), output: Box::new(output) })
    }
}

struct FakeWorker {
    is_running: Arc<AtomicBool>,
    exit_code: i32,
    log: Arc<Log>,
}

impl Worker for FakeWorker {
    fn is_running(&mut self) -> bool {
        self.is_running.load(Ordering::SeqCst)
    }

    fn exit_code(&mut self) -> Option<i32> {
        (!self.is_running()).then_some(self.exit_code)
    }
}

impl Drop for FakeWorker {
    fn drop(&mut self) {
        self.log.stopped.fetch_add(1, Ordering::SeqCst);
    }
}

fn live(mood: Mood, mut requests: PipeReader, mut answers: PipeWriter, log: &Log) {
    if matches!(mood, Mood::BrokenAtStart) {
        return;
    }
    let ping: RequestFrame = read_frame(&mut requests).unwrap();
    assert_eq!(ping.request, KernelRequest::Ping);
    if matches!(mood, Mood::StopsReading) {
        drop(requests);
        write_frame(&mut answers, &ResponseFrame { id: ping.id, result: Ok(KernelResponse::Pong) }).unwrap();
        // Keeps the answers open, so only the broken request pipe can be noticed.
        thread::sleep(LONG);
        return;
    }
    write_frame(&mut answers, &ResponseFrame { id: ping.id, result: Ok(KernelResponse::Pong) }).unwrap();
    loop {
        let RequestFrame { id, request } = match read_frame(&mut requests) {
            Ok(frame) => frame,
            Err(FrameError::Closed) => return,
            Err(error) => panic!("{error}"),
        };
        match mood {
            Mood::Hangs => {
                // Ends when the client drops its side.
                let _ = requests.read(&mut [0]);
                return;
            }
            Mood::DiesWhileAnswering => {
                let mut bytes = Vec::new();
                write_frame(&mut bytes, &ResponseFrame { id, result: Ok(KernelResponse::Pong) }).unwrap();
                answers.write_all(&bytes[..bytes.len() - 1]).unwrap();
                return;
            }
            Mood::AnswersTooMuch => {
                answers.write_all(&(MAX_FRAME_BYTES as u32 + 1).to_le_bytes()).unwrap();
                return;
            }
            Mood::AnswersNonsense => {
                answers.write_all(&[2, 0, 0, 0, 0xc1, 0xc1]).unwrap();
                return;
            }
            Mood::AnswersWithWrongId => {
                write_frame(&mut answers, &ResponseFrame { id: id + 1, result: Ok(KernelResponse::Pong) }).unwrap();
            }
            Mood::Good | Mood::ExitsAfterOneAnswer => {
                if log.busy.fetch_add(1, Ordering::SeqCst) > 0 {
                    log.has_overlapped.store(true, Ordering::SeqCst);
                }
                thread::sleep(Duration::from_millis(2));
                let result = match request {
                    KernelRequest::Topology { state } => Ok(KernelResponse::File(state.0.to_vec())),
                    _ => Ok(KernelResponse::Pong),
                };
                log.busy.fetch_sub(1, Ordering::SeqCst);
                write_frame(&mut answers, &ResponseFrame { id, result }).unwrap();
                if matches!(mood, Mood::ExitsAfterOneAnswer) {
                    return;
                }
            }
            Mood::Exits(_) | Mood::StopsReading | Mood::BrokenAtStart => return,
        }
    }
}

struct PipeWriter(Sender<Vec<u8>>);

struct PipeReader {
    chunks: Receiver<Vec<u8>>,
    left: VecDeque<u8>,
}

fn pipe() -> (PipeWriter, PipeReader) {
    let (sender, chunks) = mpsc::channel();
    (PipeWriter(sender), PipeReader { chunks, left: VecDeque::new() })
}

impl Write for PipeWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.send(bytes.to_vec()).map_err(|_| io::ErrorKind::BrokenPipe)?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Read for PipeReader {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.left.is_empty() {
            match self.chunks.recv() {
                Ok(chunk) => self.left.extend(chunk),
                Err(_) => return Ok(0),
            }
        }
        self.left.read(buffer)
    }
}
