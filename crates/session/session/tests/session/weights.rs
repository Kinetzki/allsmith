//! What parts and assemblies weigh, and where their colours are seen.

use std::{f64::consts::FRAC_1_SQRT_2, sync::Arc};

use allsmith_doc_model::{
    AssemblyId, Color, Command, Instance, InstanceId, Material, Member, ModelRef, PartId, Transform,
};
use allsmith_electronics_model::{Board, BoardId, testing::Sample};
use allsmith_session::{
    Actor, ChangedItem, ErrorCode, ExportFormat, ExportRequest, ExportTarget, SessionError, Weight,
    testing::samples::electronics,
};

use crate::common::{Rig, code, resize};

const ORANGE: Color = Color([255, 128, 0]);

fn made_of(part: PartId, name: &str, density: f64) -> Command {
    Command::SetPartLook { part, color: None, material: Some(Material { name: name.into(), density }) }
}

fn painted(part: PartId) -> Command {
    Command::SetPartLook { part, color: Some(ORANGE), material: None }
}

/// Lets each of these stand there, in this order.
fn assembly(rig: &Rig, members: &[(Member, Transform)]) -> AssemblyId {
    let id = AssemblyId::new();
    let add = |&(member, placement): &(Member, Transform)| {
        let instance = Instance { id: InstanceId::new(), name: String::new(), member, placement, grounded: true };
        Command::AddInstance { assembly: id, instance }
    };
    let name = Command::AddAssembly { id, name: "Box".into() };
    rig.user([name].into_iter().chain(members.iter().map(add)).collect()).unwrap();
    id
}

fn at(x: f64) -> Transform {
    Transform { translation: [x, 0.0, 0.0], ..Transform::IDENTITY }
}

#[track_caller]
fn assert_weighs(weight: Result<Weight, SessionError>, grams: f64, center: [f64; 3]) {
    let weight = weight.unwrap();
    assert!((weight.grams - grams).abs() < 1e-9, "{weight:?}");
    let found = weight.center.unwrap();
    assert!(found.iter().zip(center).all(|(a, b)| (a - b).abs() < 1e-9), "{found:?} and {center:?}");
}

#[test]
fn t_session_116_a_part_has_a_weight_as_soon_as_it_has_a_material() {
    let rig = Rig::app();
    let base = rig.add_box("Base", [30.0, 20.0, 10.0]);
    let weight = |part| rig.session.view().weight(ModelRef::Part(part));
    let nobody_knows = Weight { without_material: vec![base.part], ..Weight::default() };
    assert_eq!(weight(base.part), Ok(nobody_knows.clone()));

    let outcome = rig.user(vec![made_of(base.part, "Steel", 7850.0)]).unwrap();
    assert_eq!(outcome.changed, [ChangedItem::Part(base.part)]);
    assert_weighs(weight(base.part), 47.1, [15.0, 10.0, 5.0]);
    rig.user(vec![resize(&base, 20.0)]).unwrap();
    assert_weighs(weight(base.part), 94.2, [15.0, 10.0, 10.0]);
    rig.user(vec![Command::SetPartLook { part: base.part, color: None, material: None }]).unwrap();
    assert_eq!(weight(base.part), Ok(nobody_knows));

    let empty = PartId::new();
    rig.user(vec![Command::AddPart { id: empty, name: "Nothing".into() }]).unwrap();
    assert_eq!(weight(empty), Ok(Weight::default()), "nothing is missing where nothing is");
    assert_eq!(code(weight(PartId::new())), ErrorCode::NotFound);
    let nowhere = ModelRef::Assembly(AssemblyId::new());
    assert_eq!(code(rig.session.view().weight(nowhere)), ErrorCode::NotFound);
}

#[test]
fn t_session_116_an_assembly_weighs_what_its_parts_do_in_their_places() {
    let rig = Rig::app();
    let [base, lid, cable] =
        [("Base", 10.0), ("Lid", 2.0), ("Cable", 1.0)].map(|(name, height)| rig.add_box(name, [30.0, 20.0, height]));
    let (sample, without_outline) = (Sample::new(), Board::new(BoardId::new(), "Bare", None));
    let board = sample.board();
    let boards = [board.id, without_outline.id];
    rig.user(electronics(&sample, board)).unwrap();
    rig.user(vec![Command::AddBoard { board: Arc::new(without_outline) }]).unwrap();
    // Six grams each: 6000 mm³ of the one and 1200 mm³ of the other.
    rig.user(vec![made_of(base.part, "Water", 1000.0), made_of(lid.part, "Heavy", 5000.0)]).unwrap();

    let quarter = Transform { rotation: [0.0, 0.0, FRAC_1_SQRT_2, FRAC_1_SQRT_2], ..at(100.0) };
    let (cable_at, board_at) = (|x| (Member::Part(cable.part), at(x)), |board| (Member::Board(board), at(0.0)));
    let members = [
        (Member::Part(base.part), at(0.0)),
        cable_at(300.0),
        (Member::Part(base.part), quarter),
        board_at(boards[0]),
        (Member::Part(lid.part), at(200.0)),
        cable_at(400.0),
        board_at(boards[1]),
        board_at(boards[0]),
    ];
    let whole = assembly(&rig, &members);
    let weight = || rig.session.view().weight(ModelRef::Assembly(whole));
    // The middles are at 15, 10, 5, turned at 90, 15, 5, and at 215, 10, 1.
    assert_weighs(weight(), 18.0, [320.0 / 3.0, 35.0 / 3.0, 11.0 / 3.0]);
    let left_out = weight().unwrap();
    assert_eq!((left_out.without_material, left_out.boards), (vec![cable.part], boards.to_vec()));

    let empty = assembly(&rig, &[]);
    assert_eq!(rig.session.view().weight(ModelRef::Assembly(empty)), Ok(Weight::default()));
}

#[test]
fn t_session_116_colors_are_in_the_scene_and_in_step_files() {
    let rig = Rig::app();
    let [base, lid] = [("Base", 10.0), ("Lid", 2.0)].map(|(name, height)| rig.add_box(name, [30.0, 20.0, height]));
    let whole = assembly(&rig, &[(Member::Part(lid.part), at(50.0)), (Member::Part(base.part), at(0.0))]);
    let of_part = |part| rig.session.view().part_scene(part).unwrap()[0].color;
    let grey = of_part(base.part);
    let write = |model, format, path: &str| {
        let (actor, target, path) = (Actor::User, ExportTarget::Model(model), path.into());
        let request = ExportRequest { actor, target, format, path, overwrite: true, despite_problems: false };
        let written = rig.session.export(request).unwrap().path;
        String::from_utf8(rig.repository.export(written.to_str().unwrap()).unwrap()).unwrap()
    };
    let without = write(ModelRef::Part(base.part), ExportFormat::Step, "a.step");
    assert!(without.contains("Base [0.0, 0.0, 0.0] [30.0, 20.0, 10.0]\n"), "{without}");

    rig.user(vec![painted(base.part)]).unwrap();
    let orange = of_part(base.part);
    // The renderer adds up light, so half of the way to white in sRGB is about a fifth of the light.
    assert!(orange.iter().zip([1.0, 0.21586, 0.0, 1.0]).all(|(a, b)| (a - b).abs() < 1e-5), "{orange:?}");
    assert_eq!(of_part(lid.part), grey);
    let scene = rig.session.view().assembly_scene(whole).unwrap();
    assert_eq!(scene.iter().map(|body| body.color).collect::<Vec<_>>(), [grey, orange]);

    let step = write(ModelRef::Part(base.part), ExportFormat::Step, "a.step");
    assert!(step.contains("Base [0.0, 0.0, 0.0] [30.0, 20.0, 10.0] #ff8000\n"), "{step}");
    let both = write(ModelRef::Assembly(whole), ExportFormat::Step, "b.step");
    let lines: Vec<&str> = both.lines().skip(1).collect();
    assert!(!lines[0].contains('#') && lines[1].ends_with("#ff8000"), "{both}");
    let stl = write(ModelRef::Part(base.part), ExportFormat::Stl, "a.stl");
    assert!(stl.contains("Base") && !stl.contains('#'), "{stl}");
}
