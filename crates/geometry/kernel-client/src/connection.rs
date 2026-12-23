use std::{
    io::{self, Read, Write},
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use allsmith_kernel_proto::{
    FrameError, KernelError, KernelRequest, KernelResponse, RequestFrame, ResponseFrame, read_frame, write_frame,
};
use thiserror::Error;

/// How long a worker may take to end after its pipes broke.
const LAST_MOMENTS: Duration = Duration::from_secs(1);

/// Starts workers.
pub trait Launch: Send {
    fn launch(&mut self) -> io::Result<Launched>;
}

pub struct Launched {
    pub worker: Box<dyn Worker>,
    pub input: Box<dyn Write + Send>,
    pub output: Box<dyn Read + Send>,
}

/// A running worker. Dropping it ends the worker, which also breaks its pipes.
pub trait Worker: Send {
    fn is_running(&mut self) -> bool;
    /// `None` until it has ended.
    fn exit_code(&mut self) -> Option<i32>;
}

/// Why a worker cannot be used any more.
#[derive(Debug, Error)]
pub enum Failure {
    #[error("it cannot be launched: {0}")]
    Launch(#[from] io::Error),
    #[error("no answer in time")]
    TimedOut,
    #[error("it ended with exit code {}", written(*.0))]
    Ended(i32),
    #[error("the conversation broke off: {0}")]
    Broken(FrameError),
    #[error("the answer belongs to another request")]
    WrongAnswer,
    #[error("the thread that talks to it ended")]
    ThreadEnded,
}

/// Windows names its own exit codes in hexadecimal, and they are the negative ones.
fn written(exit_code: i32) -> String {
    if exit_code < 0 { format!("{exit_code:#X}") } else { exit_code.to_string() }
}

enum Answer {
    Received(ResponseFrame),
    /// The request itself is at fault, and the worker has seen nothing of it.
    NotSent(FrameError),
    Broken(FrameError),
}

/// A worker and the thread that talks to it. Pipes cannot time out, but waiting for a thread
/// can. Once the worker has ended, its pipes break and so the thread ends too.
pub struct Connection {
    worker: Box<dyn Worker>,
    requests: Sender<RequestFrame>,
    answers: Receiver<Answer>,
    next_id: u64,
}

impl Connection {
    pub fn open(launcher: &mut dyn Launch) -> Result<Self, Failure> {
        let Launched { worker, input, output } = launcher.launch()?;
        let (requests, waiting) = mpsc::channel();
        let (answered, answers) = mpsc::channel();
        let _detached: JoinHandle<()> = thread::Builder::new()
            .name("kernel-client".into())
            .spawn(move || converse(input, output, &waiting, &answered))?;
        Ok(Self { worker, requests, answers, next_id: 1 })
    }

    pub fn is_open(&mut self) -> bool {
        self.worker.is_running()
    }

    /// The outer error means that the worker is unusable, the inner one is its answer.
    pub fn call(
        &mut self,
        request: KernelRequest,
        timeout: Duration,
    ) -> Result<Result<KernelResponse, KernelError>, Failure> {
        let id = self.next_id;
        self.next_id += 1;
        self.requests.send(RequestFrame { id, request }).map_err(|_| Failure::ThreadEnded)?;
        match self.answers.recv_timeout(timeout) {
            Ok(Answer::Received(frame)) if frame.id == id => Ok(frame.result),
            Ok(Answer::Received(_)) => Err(Failure::WrongAnswer),
            Ok(Answer::NotSent(error)) => Ok(Err(KernelError::Rejected { reason: error.to_string() })),
            Ok(Answer::Broken(error @ (FrameError::Closed | FrameError::Io(_)))) => {
                Err(self.exit_code().map_or(Failure::Broken(error), Failure::Ended))
            }
            Ok(Answer::Broken(error)) => Err(Failure::Broken(error)),
            Err(RecvTimeoutError::Timeout) => Err(Failure::TimedOut),
            Err(RecvTimeoutError::Disconnected) => Err(Failure::ThreadEnded),
        }
    }

    /// For a worker whose pipes broke, which happens a moment before it has ended.
    fn exit_code(&mut self) -> Option<i32> {
        let start = Instant::now();
        loop {
            let code = self.worker.exit_code();
            if code.is_some() || start.elapsed() > LAST_MOMENTS {
                return code;
            }
            thread::sleep(Duration::from_millis(5));
        }
    }
}

fn converse(
    mut input: Box<dyn Write + Send>,
    mut output: Box<dyn Read + Send>,
    requests: &Receiver<RequestFrame>,
    answers: &Sender<Answer>,
) {
    for request in requests {
        let answer = match write_frame(&mut input, &request) {
            Ok(()) => read_frame(&mut output).map_or_else(Answer::Broken, Answer::Received),
            // Both are found before anything is written.
            Err(error @ (FrameError::TooLarge(_) | FrameError::Encode(_))) => Answer::NotSent(error),
            Err(error) => Answer::Broken(error),
        };
        let is_over = matches!(answer, Answer::Broken(_));
        if answers.send(answer).is_err() || is_over {
            return;
        }
    }
}
