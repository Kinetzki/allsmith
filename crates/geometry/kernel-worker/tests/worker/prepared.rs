//! The form in which the shapes of components are kept between sessions.

use allsmith_kernel_proto::{KernelError, ShapeFile};
use sha2::{Digest, Sha256};

use crate::{
    components::{AS_IT_IS, Loaded, MODULE, load, loaded_part, step},
    exchange::noise,
    part::Kernel,
};

const FACES: usize = 48;
/// Where the parts of a form begin: after its mark, its version, its checksum and the count of
/// what was left out come the count of colours and the colours.
const VERSION: usize = 8;
const CHECKSUM: usize = 12;
const LEFT_OUT: usize = 44;
const COUNT: usize = 48;
const COLORS: usize = 52;

fn assert_import_fails(kernel: &Kernel, name: &str, shape: ShapeFile) {
    match load(kernel, shape) {
        Err(KernelError::ImportFailed { reason }) => assert!(!reason.is_empty()),
        other => panic!("{name}: {other:?}"),
    }
}

#[test]
fn t_worker_10_a_prepared_form_that_is_not_right_is_an_error() {
    let kernel = Kernel::default();
    let good = load(&kernel, step(MODULE, AS_IT_IS)).unwrap();
    let form = good.prepared.clone().unwrap();
    let good = Loaded { prepared: None, ..good };
    let changed = |at: usize, by: u8| {
        let mut form = form.clone();
        form[at] = form[at].wrapping_add(by);
        form
    };
    let mut cases: Vec<(String, Vec<u8>)> = vec![
        ("random".into(), noise()),
        ("random after the mark".into(), [&form[..VERSION], &noise()].concat()),
        ("random after the version".into(), [&form[..CHECKSUM], &noise()].concat()),
        ("a STEP file".into(), MODULE.to_vec()),
        ("an older version".into(), changed(VERSION, 255)),
        ("a newer version".into(), changed(VERSION, 1)),
        ("a far newer version".into(), changed(VERSION + 3, 1)),
        ("something behind it".into(), [form.as_slice(), &[0]].concat()),
    ];
    let lengths = (0..60).chain((1..20).map(|part| form.len() * part / 20)).chain([form.len() - 1]);
    cases.extend(lengths.map(|length| (format!("cut off after {length} bytes"), form[..length].to_vec())));
    cases.extend((0..form.len()).step_by(form.len() / 97).map(|at| (format!("another byte at {at}"), changed(at, 1))));
    for (name, form) in cases {
        assert_import_fails(&kernel, &name, ShapeFile::Prepared(form));
        assert_eq!(loaded_part(&kernel).topology().bodies.len(), 8, "{name}");
    }
    assert_eq!(load(&kernel, ShapeFile::Prepared(form)).unwrap(), good);
}

/// The checksum is right, so only a comparison with the faces can tell.
#[test]
fn t_worker_10_a_prepared_form_needs_a_colour_for_every_face() {
    let kernel = Kernel::default();
    let form = load(&kernel, step(MODULE, AS_IT_IS)).unwrap().prepared.unwrap();
    let with_colors = |count: usize| {
        let (colors, solids) = (vec![7; 3 * count], &form[COLORS + 3 * FACES..]);
        let content = [&form[LEFT_OUT..COUNT], &(count as u32).to_le_bytes(), &colors, solids].concat();
        ShapeFile::Prepared([&form[..CHECKSUM], Sha256::digest(&content).as_slice(), &content].concat())
    };
    assert_eq!(load(&kernel, with_colors(FACES)).unwrap().colors, [[7; 3]; FACES]);
    for count in [0, FACES - 1, FACES + 1] {
        assert_import_fails(&kernel, &format!("{count} colours"), with_colors(count));
    }
}

#[test]
fn t_worker_10_files_without_a_solid_and_huge_ones_are_an_error() {
    let kernel = Kernel::default();
    let huge = || vec![b' '; 200 * 1024 * 1024 + 1];
    for (name, shape) in [
        ("empty", step(&[], AS_IT_IS)),
        ("random", step(&noise(), AS_IT_IS)),
        ("cut off", step(&MODULE[..MODULE.len() / 2], AS_IT_IS)),
        ("a huge STEP file", step(&huge(), AS_IT_IS)),
        ("a huge prepared form", ShapeFile::Prepared(huge())),
    ] {
        assert_import_fails(&kernel, name, shape);
    }
    assert_eq!(load(&kernel, step(MODULE, AS_IT_IS)).unwrap().colors.len(), FACES);
}
