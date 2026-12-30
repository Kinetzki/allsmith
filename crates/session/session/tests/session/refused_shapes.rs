//! T-SESSION-96: a 3D shape that cannot be used leaves everything as it was.

use allsmith_electronics_model::{FootprintId, limits::MAX_SHAPES};
use allsmith_kernel_proto::KernelError;
use allsmith_project_store::MAX_FILE_BYTES;
use allsmith_session::{Actor, ErrorCode, HostMode, SessionError, ShapeRequest};

use crate::{
    common::Rig,
    own_shapes::{Bench, SWITCH},
};

#[track_caller]
fn refused(bench: &Bench, request: ShapeRequest) -> SessionError {
    let before = bench.traces();
    let error = bench.rig.session.add_shape(request).unwrap_err();
    assert_eq!(bench.traces(), before, "{error}");
    error
}

#[test]
fn t_session_96_a_file_that_is_no_shape_leaves_nothing_behind() {
    let bench = Bench::new(None);
    let size = usize::try_from(MAX_FILE_BYTES).unwrap();
    bench.rig.repository.add_external("letter.step", "broken");
    bench.rig.repository.add_external("large.step", vec![0; size + 1]);
    let files = [
        ("letter.step", ErrorCode::ImportFailed, "the file could not be imported: the file is broken"),
        ("large.step", ErrorCode::FileTooLarge, "large.step is over the size limit"),
        ("nowhere.step", ErrorCode::NotFound, "nowhere.step does not exist"),
    ];
    for (file, expected, reason) in files {
        let error = refused(&bench, bench.request("R_0603", file));
        assert_eq!((error.code, error.message.as_str()), (expected, reason));
    }
    bench.add("R_0603", SWITCH).unwrap();
}

#[test]
fn t_session_96_the_geometry_program_can_fail_while_it_reads_the_file() {
    let bench = Bench::new(None);
    let only_surfaces = KernelError::ImportFailed { reason: "the file contains no solid that can be used".into() };
    let failures = [
        (only_surfaces, ErrorCode::ImportFailed),
        (KernelError::Crash, ErrorCode::KernelCrash),
        (KernelError::Timeout, ErrorCode::KernelTimeout),
        (KernelError::Unavailable { reason: "it is missing".into() }, ErrorCode::KernelUnavailable),
    ];
    for (failure, expected) in failures {
        let reason = failure.to_string();
        bench.rig.kernel.fail_next(failure);
        let error = refused(&bench, bench.request("R_0603", SWITCH));
        assert_eq!((error.code, error.message), (expected, reason));
    }
    bench.add("R_0603", SWITCH).unwrap();
}

#[test]
fn t_session_96_an_agent_stays_in_the_project_and_knows_its_present_state() {
    let bench = Bench::new(None);
    let from_agent = |file: &str, base_revision| ShapeRequest {
        actor: Actor::Agent,
        base_revision,
        ..bench.request("R_0603", file)
    };
    let now = bench.rig.base();
    for outside in ["../switch.step", "parts/../../switch.step", "C:/parts/switch.step", r"\\server\parts\switch.step"]
    {
        bench.rig.repository.add_external(outside, "switch");
        assert_eq!(refused(&bench, from_agent(outside, now)).code, ErrorCode::PathOutsideProject, "{outside}");
    }
    assert_eq!(refused(&bench, from_agent(SWITCH, now.map(|revision| revision - 1))).code, ErrorCode::StaleRevision);
    assert_eq!(refused(&bench, from_agent(SWITCH, None)).code, ErrorCode::InvalidArgs);
    bench.rig.session.add_shape(from_agent(SWITCH, now)).unwrap();
}

#[test]
fn t_session_96_a_footprint_can_be_gone_or_full() {
    let gone = Bench::new(None);
    let request = ShapeRequest { footprint: FootprintId::new(), ..gone.request("R_0603", SWITCH) };
    assert_eq!(refused(&gone, request).code, ErrorCode::NotFound);
    let long = ShapeRequest { license: "x".repeat(501), ..gone.request("R_0603", SWITCH) };
    let error = refused(&gone, long);
    assert_eq!((error.code, &error.details["field"]), (ErrorCode::InvalidArgs, &"license".into()));

    // Only the change itself finds this out, after the file has been copied.
    let full = Bench::on(Rig::app(), &["Nowhere.3dshapes/Gone.step"; MAX_SHAPES]);
    assert_eq!(refused(&full, full.request("R_0603", SWITCH)).code, ErrorCode::LimitReached);
}

#[test]
fn t_session_96_a_change_that_cannot_be_saved_takes_its_file_back() {
    let bench = Bench::on(Rig::new(HostMode::Headless), &[]);
    bench.rig.repository.fail_saves(true);
    let from_agent =
        || ShapeRequest { actor: Actor::Agent, base_revision: bench.rig.base(), ..bench.request("R_0603", SWITCH) };
    assert_eq!(refused(&bench, from_agent()).code, ErrorCode::SaveFailed);
    bench.rig.repository.fail_saves(false);
    bench.rig.session.add_shape(from_agent()).unwrap();
}
