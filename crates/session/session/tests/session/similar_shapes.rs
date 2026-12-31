//! T-SESSION-97 and T-SESSION-98: shapes of similar parts stand in for those that KiCad does not have.

use std::sync::Arc;

use allsmith_doc_model::Command;
use allsmith_electronics_model::{
    ComponentModel, Footprint, FootprintEdit, Length, LibraryRef, Presence, ShapeOrigin, testing::Sample,
};
use allsmith_part_library::SimilarPart;
use allsmith_session::{Actor, ChangeOutcome, ErrorCode, SessionError, ShapeInSight, SimilarRequest};

use crate::{
    common::{Rig, code, wait_until},
    own_shapes::Bench,
};

const RESISTOR: &str = "R_0603";
/// What the footprint names and KiCad does not have.
const GONE: &str = "Resistor.3dshapes/R_EP2.step";
const SAME: &str = "Resistor.3dshapes/R.step";
const OTHER: &str = "Coil.3dshapes/L.step";
/// Of the cube that the played kernel makes of every file.
const HEIGHT: i64 = 10_000;

fn similar(file: &str, has_same_body: bool) -> SimilarPart {
    let origin = Some(ShapeOrigin::Similar { instead_of: GONE.into() });
    let offset = [Length::from_um(500), Length::ZERO, Length::ZERO];
    let shape = ComponentModel { origin, offset, ..ComponentModel::new(file) };
    SimilarPart { name: like(file), shape, has_same_body, is_same_kind: has_same_body }
}

fn like(file: &str) -> LibraryRef {
    let (library, name) = file.split_once(".3dshapes/").unwrap();
    LibraryRef::new(library, name.trim_end_matches(".step"))
}

/// KiCad has two shapes, and the footprint of resistors is similar to theirs.
fn offer(rig: &Rig) {
    for file in [SAME, OTHER] {
        rig.library.add_shape(file, file.as_bytes());
    }
    rig.library.add_similar(RESISTOR, vec![similar(SAME, true), similar(OTHER, false)]);
}

fn resistor() -> Footprint {
    let footprint = Footprint::clone(&Sample::new().with("R", &["R1"]).footprints[0]);
    assert_eq!(footprint.name, RESISTOR);
    Footprint { models: vec![ComponentModel::new(GONE)], height: None, ..footprint }
}

/// The shapes of a footprint once it is in the project.
fn added(rig: &Rig, footprint: Footprint) -> Vec<ComponentModel> {
    let id = footprint.id;
    rig.user(vec![Command::AddFootprint { footprint: Arc::new(footprint) }]).unwrap();
    let project = Arc::clone(&rig.session.snapshot().project);
    project.catalog().footprint(id).unwrap().models.clone()
}

/// With the copy that the project has of it.
fn copied(rig: &Rig, part: SimilarPart) -> ComponentModel {
    let copy = rig.repository.imports().into_iter().next_back();
    assert!(copy.is_some());
    ComponentModel { copy, ..part.shape }
}

#[test]
fn t_session_97_a_new_footprint_without_a_shape_gets_that_of_the_same_body() {
    let rig = Rig::app();
    offer(&rig);
    let models = added(&rig, resistor());
    assert_eq!(rig.repository.imports().len(), 1);
    assert_eq!(models, [copied(&rig, similar(SAME, true))]);
}

#[test]
fn t_session_97_all_others_stay_as_they_are() {
    let missing = || vec![ComponentModel::new(GONE)];
    let with_height = Footprint { height: Some(Length::from_um(HEIGHT)), ..resistor() };
    let without_shape = Footprint { models: Vec::new(), ..resistor() };
    let unlike = Footprint { name: "L_1206".into(), ..resistor() };
    for (footprint, models) in [(with_height, missing()), (without_shape, Vec::new()), (unlike, missing())] {
        let rig = Rig::app();
        offer(&rig);
        assert_eq!((added(&rig, footprint), rig.repository.imports().len()), (models, 0));
    }

    let rig = Rig::app();
    offer(&rig);
    rig.library.add_similar(RESISTOR, vec![similar(OTHER, false)]);
    assert_eq!((added(&rig, resistor()), rig.repository.imports().len()), (missing(), 0));

    let rig = Rig::app();
    offer(&rig);
    rig.library.add_shape(GONE, b"its own");
    let [own] = &added(&rig, resistor())[..] else { panic!("one shape") };
    assert_eq!((own.file.as_str(), own.copy.is_some(), &own.origin), (GONE, true, &None));
}

#[test]
fn t_session_97_a_refused_change_leaves_no_copy() {
    let rig = Rig::app();
    offer(&rig);
    let add = Command::AddFootprint { footprint: Arc::new(resistor()) };
    assert!(rig.user(vec![add.clone(), add]).is_err());
    assert_eq!(rig.repository.imports().len(), 0);
}

#[test]
fn t_session_97_the_library_says_beforehand_what_a_footprint_gets() {
    let rig = Rig::app();
    let name = LibraryRef::new("Resistor", RESISTOR);
    let put =
        |footprint: Footprint| rig.library.replace_footprint(Footprint { source: Some(name.clone()), ..footprint });
    let in_sight = || rig.session.view().shape_in_sight(&name).unwrap();
    let hole = Presence { in_bill: false, in_placement: false, ..Presence::default() };
    put(Footprint { models: Vec::new(), presence: hole, ..resistor() });
    assert_eq!(in_sight(), ShapeInSight::Nothing);
    put(resistor());
    assert_eq!(in_sight(), ShapeInSight::Missing { similar: 0 });
    offer(&rig);
    assert_eq!(in_sight(), ShapeInSight::Similar { name: like(SAME) });
    put(Footprint { height: Some(Length::from_um(HEIGHT)), ..resistor() });
    assert_eq!(in_sight(), ShapeInSight::Missing { similar: 2 });
    rig.library.add_shape(GONE, b"its own");
    assert_eq!(in_sight(), ShapeInSight::Own);
}

/// A board with three resistors that came into the project before anything similar was known.
fn old_project() -> Bench {
    let bench = Bench::new(Some(GONE));
    set_height(&bench, None);
    offer(&bench.rig);
    let is_loaded =
        || bench.rig.session.view().boxes_on_board(bench.board).unwrap().iter().all(|found| !found.is_loading);
    wait_until(is_loaded);
    bench
}

fn use_similar(bench: &Bench, names: &[&str], like: Option<LibraryRef>) -> Result<ChangeOutcome, SessionError> {
    let footprints = names.iter().map(|name| bench.footprint(name).id).collect();
    bench.rig.session.use_similar(SimilarRequest { actor: Actor::User, base_revision: None, footprints, like })
}

fn set_height(bench: &Bench, um: Option<i64>) {
    let edits = vec![FootprintEdit::SetHeight { height: um.map(Length::from_um) }];
    bench.rig.user(vec![Command::EditFootprint { footprint: bench.footprint(RESISTOR).id, edits }]).unwrap();
}

#[test]
fn t_session_98_what_is_missing_is_listed_by_footprint() {
    let bench = old_project();
    let missing = || bench.rig.session.view().missing_shapes(bench.board).unwrap();
    let [found] = &missing()[..] else { panic!("one footprint") };
    let components: Vec<_> = found.components.iter().map(|component| component.reference.as_str()).collect();
    assert_eq!((found.footprint, &components[..]), (bench.footprint(RESISTOR).id, &["R1", "R2", "R3"][..]));
    assert!(found.reason.contains(GONE), "{}", found.reason);
    assert_eq!((&found.stands_in, &found.similar), (&None, &vec![similar(SAME, true), similar(OTHER, false)]));

    use_similar(&bench, &[RESISTOR], None).unwrap();
    let [found] = &missing()[..] else { panic!("it is not its own shape") };
    assert_eq!(found.reason, "the 3D shape of a similar part stands in for it");
    assert_eq!((found.stands_in.as_deref(), found.components.len()), (Some(SAME), 3));
    set_height(&bench, Some(HEIGHT + 200));
    assert_eq!(missing(), []);
}

#[test]
fn t_session_98_all_that_differ_only_below_get_a_shape_in_one_step() {
    let bench = old_project();
    let session = &bench.rig.session;
    let before = session.snapshot();
    let outcome = use_similar(&bench, &[RESISTOR, "Pins_1x02"], None).unwrap();
    assert_eq!([outcome.revision, bench.rig.revision()], [before.revision + 1; 2]);
    assert_eq!(session.snapshot().undo.as_ref().unwrap().label, "Use similar 3D shapes");
    let shape = copied(&bench.rig, similar(SAME, true));
    let place = shape.place();
    assert_eq!(bench.footprint(RESISTOR).models, [shape]);
    assert_eq!(bench.footprint("Pins_1x02").models, [ComponentModel::new(GONE)]);
    wait_until(|| bench.cubes().len() == 3);
    assert_eq!(bench.cubes(), bench.on_each(&place));

    let again = use_similar(&bench, &[RESISTOR], None).unwrap();
    assert_eq!((again.revision, again.changed.len()), (outcome.revision, 0));
    session.undo(Actor::User, None).unwrap();
    assert_eq!(session.snapshot().project, before.project);
}

#[test]
fn t_session_98_another_one_can_be_chosen_and_takes_the_place_of_the_first() {
    let bench = old_project();
    use_similar(&bench, &[RESISTOR], None).unwrap();
    use_similar(&bench, &[RESISTOR], Some(like(OTHER))).unwrap();
    let files: Vec<_> = bench.footprint(RESISTOR).models.iter().map(|shape| shape.file.clone()).collect();
    assert_eq!(files, [OTHER]);
    let height = bench.rig.session.view().similar_height(bench.footprint(RESISTOR).id, &like(OTHER)).unwrap();
    assert_eq!(height, Length::from_um(HEIGHT));

    let nobody = Some(LibraryRef::new("Resistor", "Nobody"));
    let before = bench.traces();
    assert_eq!(code(use_similar(&bench, &[RESISTOR], nobody)), ErrorCode::NotFound);
    assert_eq!(bench.traces(), before);
}

#[test]
fn t_session_98_a_shape_that_misses_the_entered_height_has_to_be_chosen() {
    for (height, is_used) in [(HEIGHT - 300, false), (HEIGHT + 200, true)] {
        let bench = old_project();
        set_height(&bench, Some(height));
        use_similar(&bench, &[RESISTOR], None).unwrap();
        assert_eq!(bench.footprint(RESISTOR).models[0].file == SAME, is_used, "{height}");
        use_similar(&bench, &[RESISTOR], Some(like(OTHER))).unwrap();
        assert_eq!(bench.footprint(RESISTOR).models[0].file, OTHER);
    }
}

#[test]
fn t_session_98_a_shape_that_cannot_be_read_leaves_nothing_behind() {
    let bench = old_project();
    bench.rig.library.add_similar(RESISTOR, vec![similar("Resistor.3dshapes/Lost.step", true)]);
    let before = bench.traces();
    assert_eq!(code(use_similar(&bench, &[RESISTOR], None)), ErrorCode::NotFound);
    assert_eq!(bench.traces(), before);
}
