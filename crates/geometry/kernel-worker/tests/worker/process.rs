//! The real worker program, alone and behind the real client.

use std::{
    io::{Read, Write},
    process::{Child, ChildStdin, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use allsmith_doc_model::{AxisRef, BodyOperation, ExtrudeDirection, FeatureKind, PlaneRef};
use allsmith_kernel_client::KernelClient;
use allsmith_kernel_proto::{
    ExchangeFormat, Kernel as _, KernelError, KernelRequest, KernelResponse, RequestFrame, ResponseFrame, ShapeFile,
    StateId, Tolerance, ViewRequest, read_frame, write_frame,
};

use crate::part::{GROUND, Kernel, Part};

const WORKER: &str = env!("CARGO_BIN_EXE_kernel-worker");
const PATIENCE: Duration = Duration::from_secs(30);

fn client(timeout: Duration) -> Kernel {
    let client = KernelClient::with_timeout(WORKER.into(), timeout);
    Kernel::new(move |request| client.call(request))
}

fn extrude(sketch: allsmith_doc_model::FeatureId, distance: f64, operation: BodyOperation) -> FeatureKind {
    FeatureKind::Extrude {
        sketch,
        distance,
        direction: ExtrudeDirection::Normal,
        until: None,
        other_side: None,
        operation,
    }
}

/// A block of 10 x 20 x 30 mm.
fn block(kernel: &Kernel) -> Part {
    let mut part = Part::on(kernel);
    let sketch = part.sketch(GROUND, |draw| {
        draw.rectangle([0.0, 0.0], [10.0, 20.0]);
    });
    part.add(extrude(sketch, 30.0, BodyOperation::NewBody));
    part
}

#[test]
fn t_seam_09_a_part_is_rebuilt_through_the_client() {
    let mut part = block(&client(PATIENCE));
    let face = part.face_facing([0.0, 0.0, 1.0]);
    let sketch = part.sketch(PlaneRef::on(face), |draw| {
        draw.circle([0.0, 0.0], 2.0);
    });
    part.add(extrude(sketch, 5.0, BodyOperation::Join { target: None }));
    let expected = 6000.0 + std::f64::consts::PI * 4.0 * 5.0;
    assert!((part.volume() - expected).abs() < 1e-6 * expected);
    let meshes = part.meshes(0.1, 15.0);
    assert_eq!((meshes.len(), meshes[0].mesh.faces.len()), (1, 8));
}

#[test]
fn t_seam_10_a_view_crosses_the_pipe() {
    let part = block(&client(PATIENCE));
    let view = ViewRequest::new([0.0, -1.0, 0.0], [0.0, 0.0, 1.0]);
    let request = KernelRequest::ProjectView { items: vec![part.placed("block", [0.0; 3])], view };
    let Ok(KernelResponse::View(view)) = part.kernel.call(request) else { panic!("no view") };
    assert_eq!((view.visible.len(), view.hidden.len()), (4, 0));
}

#[test]
fn t_seam_13_good_and_bad_requests_get_a_result_or_an_error() {
    let mut part = block(&client(PATIENCE));
    let edges = vec![part.edge_at([10.0, 0.0, 15.0])];
    let refused = part.try_add(FeatureKind::Fillet { edges: edges.clone(), radius: 50.0 });
    assert!(matches!(refused, Err(KernelError::Rejected { .. })), "{refused:?}");
    part.add(FeatureKind::Fillet { edges, radius: 2.0 });
    assert_eq!(part.topology().bodies[0].faces.len(), 7);
}

/// OCCT reports on STEP files on stdout, which must not end up between the frames.
#[test]
fn occt_messages_stay_out_of_the_protocol() {
    let kernel = client(PATIENCE);
    let part = block(&kernel);
    let items = vec![part.placed("block", [0.0; 3]).into()];
    let Ok(KernelResponse::File(bytes)) = kernel.call(KernelRequest::Export { items, format: ExchangeFormat::Step })
    else {
        panic!("no file")
    };
    let mut copy = Part::on(&kernel);
    let import = |bytes: &[u8], part: &mut Part| {
        let kind = FeatureKind::Imported { file: "imports/a.step".into(), source_name: "a.step".into() };
        part.try_import(kind, Some(bytes.to_vec()))
    };
    import(&bytes, &mut copy).unwrap();
    assert!((copy.volume() - 6000.0).abs() < 1e-3);
    let broken = import(b"ISO-10303-21; nonsense", &mut Part::on(&kernel));
    assert!(matches!(broken, Err(KernelError::ImportFailed { .. })), "{broken:?}");
    assert_eq!(kernel.call(KernelRequest::Ping), Ok(KernelResponse::Pong));
}

/// Colours are read by another part of OCCT, and so is the prepared form.
#[test]
fn occt_messages_about_components_stay_out_of_the_protocol() {
    let kernel = client(PATIENCE);
    let step = |file: &[u8]| ShapeFile::Step { file: file.to_vec(), scale: [1.0; 3] };
    let load = |shape: ShapeFile| kernel.call(KernelRequest::LoadShape { output: StateId([1; 32]), shape });
    let module = include_bytes!("files/module.step");
    let Ok(KernelResponse::Shape { colors, prepared: Some(form), .. }) = load(step(module)) else { panic!("no shape") };
    assert_eq!(colors.len(), 48);
    let cut_off = ShapeFile::Prepared(form[..form.len() / 2].to_vec());
    for broken in [step(b"ISO-10303-21; nonsense"), step(&module[..module.len() / 2]), cut_off] {
        let answer = load(broken);
        assert!(matches!(answer, Err(KernelError::ImportFailed { .. })), "{answer:?}");
    }
    assert!(load(ShapeFile::Prepared(form)).is_ok());
    assert_eq!(kernel.call(KernelRequest::Ping), Ok(KernelResponse::Pong));
}

#[test]
fn t_ref_05_a_new_process_gives_the_same_references() {
    let build = || {
        let mut part = block(&client(PATIENCE));
        let sketch = part.sketch(PlaneRef::Xy { offset: 25.0 }, |draw| {
            draw.rectangle([-1.0, 8.0], [11.0, 12.0]);
        });
        let slot = part.add(extrude(sketch, 10.0, BodyOperation::Cut { target: None }));
        part.add(FeatureKind::LinearPattern {
            source: vec![slot],
            axis: AxisRef::Y,
            spacing: 5.0,
            count: 2,
            second: None,
        });
        let edges = vec![part.edge_at([0.0, 0.0, 15.0]), part.edge_at([10.0, 0.0, 15.0])];
        part.add(FeatureKind::Fillet { edges, radius: 2.0 });
        let body = part.topology().bodies.remove(0);
        let round = |middle: [f64; 3]| middle.map(|value| (value * 1e6).round() as i64);
        let faces = body.faces.into_iter().map(|face| (face.reference, round(face.origin)));
        let edges = body.edges.into_iter().map(|edge| (edge.reference, round(edge.origin)));
        let mut all: Vec<_> = faces.chain(edges).collect();
        all.sort_unstable();
        all
    };
    assert_eq!(build(), build());
}

/// Tessellating a ball to a millionth of a millimetre takes far longer than the timeout.
fn endless(part: &Part) -> KernelRequest {
    KernelRequest::Tessellate { state: part.state.unwrap(), tolerance: Tolerance { linear: 1e-7, angular: 0.01 } }
}

fn ball(kernel: &Kernel) -> Part {
    let mut part = Part::on(kernel);
    let sketch = part.sketch(PlaneRef::Xz { offset: 0.0 }, |draw| {
        draw.arc([0.0, 0.0], [0.0, -50.0], [0.0, 50.0]);
        draw.line([0.0, 50.0], [0.0, -50.0]);
    });
    part.add(FeatureKind::Revolve { sketch, axis: AxisRef::Z, angle: 360.0, operation: BodyOperation::NewBody });
    part
}

#[test]
#[ignore = "slow"]
fn t_kclient_03_a_busy_worker_is_killed_and_its_states_are_gone() {
    let kernel = client(Duration::from_secs(2));
    let part = ball(&kernel);
    assert_eq!(kernel.call(endless(&part)), Err(KernelError::Timeout));
    let state = part.state.unwrap();
    assert_eq!(kernel.call(KernelRequest::Topology { state }), Err(KernelError::UnknownState));
}

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _already_ended = self.0.kill();
        self.0.wait().unwrap();
    }
}

fn start() -> (Running, ChildStdin) {
    let mut command = Command::new(WORKER);
    // Libraries must be found beside the program, not through PATH.
    command.env("PATH", "").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = command.spawn().unwrap();
    let input = child.stdin.take().unwrap();
    (Running(child), input)
}

fn exit_code(worker: &mut Running) -> Option<i32> {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(20) {
        if let Some(status) = worker.0.try_wait().unwrap() {
            return status.code();
        }
        thread::sleep(Duration::from_millis(20));
    }
    panic!("the worker is still running");
}

#[test]
fn t_seam_11_replies_are_framed_and_carry_matching_ids() {
    let (mut worker, mut input) = start();
    let mut output = worker.0.stdout.take().unwrap();
    for id in [7, 8, 1000] {
        write_frame(&mut input, &RequestFrame { id, request: KernelRequest::Ping }).unwrap();
        let reply: ResponseFrame = read_frame(&mut output).unwrap();
        assert_eq!(reply, ResponseFrame { id, result: Ok(KernelResponse::Pong) });
    }
    drop(input);
    assert_eq!(exit_code(&mut worker), Some(0));
    let mut rest = Vec::new();
    output.read_to_end(&mut rest).unwrap();
    assert!(rest.is_empty(), "stdout holds more than frames");
}

#[test]
fn t_seam_11_a_malformed_frame_ends_the_worker() {
    for bytes in [vec![0xff; 4], vec![2, 0, 0, 0, 0xc1, 0xc1]] {
        let (mut worker, mut input) = start();
        input.write_all(&bytes).unwrap();
        assert_eq!(exit_code(&mut worker), Some(1));
    }
}

/// When the app dies its pipes close. A worker deep in a calculation must notice.
#[test]
#[ignore = "slow"]
fn a_busy_worker_does_not_outlive_the_program_behind_it() {
    let (mut worker, input) = start();
    let output = worker.0.stdout.take().unwrap();
    let pipes = std::cell::RefCell::new((Some(input), output));
    let kernel = std::rc::Rc::new(pipes);
    let talk = kernel.clone();
    let part = ball(&Kernel::new(move |request| {
        let (input, output) = &mut *talk.borrow_mut();
        write_frame(input.as_mut().unwrap(), &RequestFrame { id: 1, request }).unwrap();
        read_frame::<ResponseFrame>(output).unwrap().result
    }));
    let mut input = kernel.borrow_mut().0.take().unwrap();
    write_frame(&mut input, &RequestFrame { id: 2, request: endless(&part) }).unwrap();
    thread::sleep(Duration::from_millis(200));
    assert!(worker.0.try_wait().unwrap().is_none(), "the calculation must still run");
    drop(input);
    assert_eq!(exit_code(&mut worker), Some(1));
}
