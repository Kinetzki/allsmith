//! The real geometry worker, in the place of the process that the program talks to.

use std::{
    mem,
    sync::{Mutex, mpsc},
    thread,
};

use allsmith_kernel_proto::{Kernel, KernelError, KernelRequest, KernelResponse, ShapeFile};
use kernel_worker::Worker;

/// STEP files that end the worker's process. Whatever it held is lost then.
pub const CRASHES: &[u8] = b"crashes the worker";
pub const HANGS: &[u8] = b"takes longer than the worker may";

type Answer = Result<KernelResponse, KernelError>;

enum Order {
    Ask(KernelRequest, mpsc::Sender<Answer>),
    Restart,
}

/// What the worker was asked to make.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Made {
    Step,
    Prepared,
    Solid,
}

/// Lives on a thread of its own, because it cannot move between threads.
pub struct RealWorker {
    orders: mpsc::Sender<Order>,
    made: Mutex<Vec<Made>>,
    problem: Mutex<Option<KernelError>>,
}

impl Default for RealWorker {
    fn default() -> Self {
        let (orders, received) = mpsc::channel();
        thread::spawn(move || {
            let mut worker = Worker::default();
            for order in received {
                let Order::Ask(request, answer) = order else {
                    worker = Worker::default();
                    continue;
                };
                // Whoever asked is gone if a test failed meanwhile.
                let _ = answer.send(answer_of(&mut worker, request));
            }
        });
        Self { orders, made: Mutex::default(), problem: Mutex::default() }
    }
}

fn answer_of(worker: &mut Worker, request: KernelRequest) -> Answer {
    let failure = match &request {
        KernelRequest::LoadShape { shape: ShapeFile::Step { file, .. }, .. } if file == CRASHES => KernelError::Crash,
        KernelRequest::LoadShape { shape: ShapeFile::Step { file, .. }, .. } if file == HANGS => KernelError::Timeout,
        _ => return worker.handle(request),
    };
    *worker = Worker::default();
    Err(failure)
}

impl RealWorker {
    /// Everything it was asked to make since the last call.
    pub fn made(&self) -> Vec<Made> {
        mem::take(&mut *self.made.lock().unwrap())
    }

    pub fn restart(&self) {
        self.orders.send(Order::Restart).unwrap();
    }

    /// Answers everything with this error from now on, or works again.
    pub fn fail(&self, problem: Option<KernelError>) {
        *self.problem.lock().unwrap() = problem;
    }
}

impl Kernel for RealWorker {
    fn call(&self, request: KernelRequest) -> Answer {
        if let Some(problem) = &*self.problem.lock().unwrap() {
            return Err(problem.clone());
        }
        let made = match &request {
            KernelRequest::Build { .. } => Some(Made::Solid),
            KernelRequest::LoadShape { shape: ShapeFile::Step { .. }, .. } => Some(Made::Step),
            KernelRequest::LoadShape { shape: ShapeFile::Prepared(_), .. } => Some(Made::Prepared),
            _ => None,
        };
        self.made.lock().unwrap().extend(made);
        let (answer, answered) = mpsc::channel();
        self.orders.send(Order::Ask(request, answer)).unwrap();
        answered.recv().unwrap()
    }
}
