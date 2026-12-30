use std::io::{Read, Write};

use allsmith_kernel_proto::{FrameError, KernelRequest, RequestFrame, ResponseFrame, read_frame, write_frame};

use crate::{Worker, error::rejected};

type Received = Result<RequestFrame, FrameError>;

/// The frames of a stream until it ends. An unreadable frame is the last one, because what
/// follows it cannot be trusted either.
pub fn requests(mut input: impl Read) -> impl Iterator<Item = Received> {
    let mut is_over = false;
    std::iter::from_fn(move || {
        if is_over {
            return None;
        }
        let frame = read_frame(&mut input);
        is_over = frame.is_err();
        (!matches!(frame, Err(FrameError::Closed))).then_some(frame)
    })
}

/// Answers one request after another. Stops with an error at a frame that could not be read.
pub fn serve(
    requests: impl IntoIterator<Item = Received>,
    mut output: impl Write,
    worker: &mut Worker,
) -> Result<(), FrameError> {
    for frame in requests {
        let RequestFrame { id, request } = frame?;
        let kind = kind(&request);
        let result = worker.handle(request);
        if let Err(error) = &result {
            eprintln!("{kind} failed: {error}");
        }
        match write_frame(&mut output, &ResponseFrame { id, result }) {
            // Checked before anything is written, so the pipe is still in order.
            Err(FrameError::TooLarge(bytes)) => {
                eprintln!("the answer to {kind} is too large: {bytes} bytes");
                write_frame(&mut output, &ResponseFrame { id, result: Err(rejected("the result is too large")) })?;
            }
            written => written?,
        }
    }
    Ok(())
}

fn kind(request: &KernelRequest) -> &'static str {
    match request {
        KernelRequest::Ping => "ping",
        KernelRequest::Build { .. } => "build",
        KernelRequest::LoadShape { .. } => "load shape",
        KernelRequest::Tessellate { .. } => "tessellate",
        KernelRequest::Topology { .. } => "topology",
        KernelRequest::Outline { .. } => "outline",
        KernelRequest::Borders { .. } => "borders",
        KernelRequest::Interference { .. } => "interference",
        KernelRequest::Measure { .. } => "measure",
        KernelRequest::ProjectView { .. } => "project view",
        KernelRequest::Sightings { .. } => "sightings",
        KernelRequest::Export { .. } => "export",
    }
}

#[cfg(test)]
mod tests {
    use allsmith_kernel_proto::KernelResponse;

    use super::*;

    fn ping(id: u64) -> Vec<u8> {
        let mut bytes = Vec::new();
        write_frame(&mut bytes, &RequestFrame { id, request: KernelRequest::Ping }).unwrap();
        bytes
    }

    #[test]
    fn t_seam_11_answers_carry_the_id_of_their_request() {
        let input = [ping(3), ping(9)].concat();
        let mut output = Vec::new();
        serve(requests(input.as_slice()), &mut output, &mut Worker::default()).unwrap();
        let mut output = output.as_slice();
        for id in [3, 9] {
            let frame: ResponseFrame = read_frame(&mut output).unwrap();
            assert_eq!(frame, ResponseFrame { id, result: Ok(KernelResponse::Pong) });
        }
        assert!(output.is_empty());
    }

    #[test]
    fn a_damaged_frame_ends_the_service_after_the_requests_before_it() {
        let input = [ping(1), vec![2, 0, 0, 0, 0xc1, 0xc1], ping(2)].concat();
        let mut output = Vec::new();
        let result = serve(requests(input.as_slice()), &mut output, &mut Worker::default());
        assert!(matches!(result, Err(FrameError::Decode(_))), "{result:?}");
        let mut output = output.as_slice();
        assert_eq!(read_frame::<ResponseFrame>(&mut output).unwrap().id, 1);
        assert!(output.is_empty());
    }
}
