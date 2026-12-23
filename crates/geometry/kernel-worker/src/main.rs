//! Reads requests from stdin and answers on stdout until stdin closes.

use std::{
    fs::File,
    io::{self, BufReader, BufWriter},
    process::ExitCode,
    sync::mpsc,
    thread,
    time::Duration,
};

use kernel_worker::{Worker, requests, serve};

/// How long a request may still run once nobody waits for its answer.
const GRACE: Duration = Duration::from_secs(1);

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("kernel-worker stops: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    // The protocol keeps the real stdout for itself before everything else is sent to stderr.
    let output = own_stdout()?;
    allsmith_occt_bridge::prepare_process()?;

    // Another thread reads, so the end of the program behind stdin is noticed even while OCCT
    // is busy. Without that a long calculation would outlive the app.
    let (sender, received) = mpsc::channel();
    thread::Builder::new().name("stdin".into()).spawn(move || {
        for frame in requests(BufReader::new(io::stdin())) {
            if sender.send(frame).is_err() {
                break;
            }
        }
        drop(sender);
        thread::sleep(GRACE);
        eprintln!("kernel-worker stops in the middle of a request, because stdin is closed");
        std::process::exit(1);
    })?;
    serve(received, BufWriter::new(output), &mut Worker::default())?;
    Ok(())
}

#[cfg(windows)]
fn own_stdout() -> io::Result<File> {
    use std::os::windows::io::AsHandle;
    Ok(io::stdout().as_handle().try_clone_to_owned()?.into())
}
