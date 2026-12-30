//! T-SESSION-123: a case around a board is planned without a trace, and made with its lid and an assembly in one undo
//! step.

use std::{sync::Arc, thread, time::Duration};

use allsmith_doc_model::{Assembly, Command, FeatureKind, Member, NumberEdit, PartId, Point2, Project, SketchGeometry};
use allsmith_electronics_model::{
    Angle, Board, BoardEdit, BoardId, BoardOutline, Footprint, FootprintId, Length, LooseFootprint, LooseId, PadKind,
    Point, Presence, Shape, Side, Size, testing::Sample,
};
use allsmith_session::{
    Actor, CaseChoices, CaseOpening, CasePlan, CaseRequest, ErrorCode, MadeCase, NeededPart, SessionError,
    StandardKind, testing::samples::electronics,
};

use crate::{
    board_bodies::sample,
    common::{Rig, code},
};

const HEADER: &str = "Pins.3dshapes/Pins_1x02.step";
const ONLY_A_HOLE: Presence = Presence { on_board: true, in_bill: false, in_placement: false };

/// The board "Main" of 50 × 30 mm with a hole for an M3 screw in each corner. R1 is on its front and R2 on its back.
/// The pins J1 are at its right edge. They are 8.5 mm high and go through the board.
struct Bench {
    rig: Rig,
    board: BoardId,
}

fn footprint<'a>(sample: &'a mut Sample, name: &str) -> &'a mut Footprint {
    Arc::make_mut(sample.footprints.iter_mut().find(|footprint| footprint.name == name).unwrap())
}

fn hole(footprint: FootprintId, name: &str, at: Point) -> Arc<LooseFootprint> {
    Arc::new(LooseFootprint {
        id: LooseId::new(),
        reference: name.into(),
        value: String::new(),
        footprint,
        at,
        angle: Angle::ZERO,
        side: Side::Front,
        locked: false,
        fitted: true,
        presence: ONLY_A_HOLE,
        pads: Default::default(),
        reference_text: None,
        value_text: None,
    })
}

impl Bench {
    fn new() -> Self {
        Self::with(None, |_, _| {})
    }

    fn with(header: Option<&str>, change: impl FnOnce(&mut Sample, &mut Board)) -> Self {
        let (mut sample, mut board) = sample(None, header);
        footprint(&mut sample, "Pins_1x02").height = Some(Length::from_um(8_500));
        let mut screw = Footprint::clone(sample.footprint("Pins_1x02"));
        (screw.id, screw.name, screw.source) = (FootprintId::new(), "MountingHole_3.2mm_M3".into(), None);
        (screw.height, screw.models) = (None, Vec::new());
        screw.pads.truncate(1);
        let pad = &mut screw.pads[0];
        (pad.kind, pad.number, pad.at) = (PadKind::Hole, "".into(), Point::ORIGIN);
        pad.hole = Some(Size::square(Length::from_um(3_200)));

        Arc::make_mut(&mut board.placements[1]).side = Side::Back;
        Arc::make_mut(&mut board.placements[2]).at = Point::um(48_500, 15_000);
        for (index, (x, y)) in [(4, 4), (46, 4), (46, 26), (4, 26)].into_iter().enumerate() {
            board.loose.push(hole(screw.id, &format!("H{}", index + 1), Point::um(x * 1000, y * 1000)));
        }
        sample.footprints.push(Arc::new(screw));
        change(&mut sample, &mut board);

        let rig = Rig::app();
        rig.library.add_shape(HEADER, HEADER.as_bytes());
        let id = board.id;
        rig.user(electronics(&sample, board)).unwrap();
        Self { rig, board: id }
    }

    fn plan(&self, choices: &CaseChoices) -> Result<CasePlan, SessionError> {
        self.rig.session.view().plan_case(self.board, choices)
    }

    fn suggested(&self) -> CasePlan {
        self.plan(&CaseChoices::default()).unwrap()
    }

    fn make_as(
        &self,
        actor: Actor,
        base_revision: Option<u64>,
        choices: CaseChoices,
    ) -> Result<MadeCase, SessionError> {
        self.rig.session.make_case(CaseRequest { actor, base_revision, board: self.board, choices })
    }

    fn make(&self) -> MadeCase {
        self.make_as(Actor::User, None, CaseChoices::default()).unwrap()
    }

    fn project(&self) -> Arc<Project> {
        Arc::clone(&self.rig.session.snapshot().project)
    }

    fn steps(&self, part: PartId) -> Vec<String> {
        let project = self.project();
        let is_outline = |kind: &FeatureKind| matches!(kind, FeatureKind::Sketch { .. });
        let steps = project.part(part).unwrap().features.iter().filter(|step| !is_outline(&step.kind));
        steps.map(|step| step.name.clone()).collect()
    }

    /// Where the points of an outline lie, except for the origin.
    fn points(&self, part: PartId, outline: &str) -> Vec<Point2> {
        let project = self.project();
        let step = project.part(part).unwrap().features.iter().find(|step| step.name == outline).unwrap();
        let FeatureKind::Sketch { sketch } = &step.kind else { panic!("{outline} is no sketch") };
        let points = sketch.entities.iter().filter_map(|entity| match entity.geometry {
            SketchGeometry::Point { at } if at != [0.0, 0.0] => Some(at),
            _ => None,
        });
        points.collect()
    }
}

fn names(project: &Project) -> (Vec<&str>, Vec<&str>) {
    let parts = project.parts.iter().map(|part| part.name.as_str());
    (parts.collect(), project.assemblies.iter().map(|assembly| assembly.name.as_str()).collect())
}

fn screwed(length: f64) -> [NeededPart; 2] {
    let part = |kind, length| NeededPart { kind, size: "M3", length, count: 4 };
    [part(StandardKind::CapScrew, Some(length)), part(StandardKind::Insert, None)]
}

#[test]
fn t_session_123_a_plan_comes_from_the_board_and_changes_nothing() {
    let bench = Bench::new();
    let before = bench.rig.fingerprint();
    let plan = bench.suggested();
    assert_eq!(bench.rig.fingerprint(), before);

    // The pins are 8.5 mm high. The lid is a little higher than 2 mm above them, so that a usual screw fits.
    assert!((10.5..16.5).contains(&plan.sizes.above), "{plan:?}");
    assert_eq!((plan.sizes.below, plan.follows_outline, plan.screws), (5.0, true, true));
    let length = plan.parts[0].length.unwrap();
    assert_eq!(plan.parts, screwed(length));
    assert_eq!(plan.openings, [CaseOpening { component: "J1".to_owned(), is_open: true }]);
    assert_eq!(plan.not_done, Vec::<String>::new());

    let wide = bench.plan(&CaseChoices { wall: Some(3.0), ..CaseChoices::default() }).unwrap();
    assert_eq!((wide.sizes.wall, wide.sizes.floor), (3.0, plan.sizes.floor));
}

#[test]
fn t_session_123_a_case_its_lid_and_an_assembly_come_in_one_undo_step() {
    let bench = Bench::new();
    let before = bench.project();
    let made = bench.make();
    assert_eq!(made.outcome.failures, vec![]);
    assert_eq!(made.plan, bench.suggested());

    let project = bench.project();
    assert_eq!(names(&project), (vec!["Main case", "Main lid"], vec!["Main in its case"]));
    assert_eq!([project.parts[0].id, project.parts[1].id], [made.case, made.lid]);
    assert!(bench.steps(made.case).contains(&"Opening for J1".to_owned()));
    assert_eq!(bench.steps(made.lid)[..2], ["Lid", "Lip"]);
    let wall = project.numbers.iter().find(|number| number.name == "case_wall").unwrap();
    assert_eq!(wall.value, 2.0);

    let Assembly { id, instances, joints, .. } = project.assemblies.first().unwrap();
    assert_eq!(*id, made.assembly);
    let stands: Vec<_> = instances.iter().map(|instance| (instance.name.as_str(), instance.member)).collect();
    let members = [Member::Part(made.case), Member::Board(bench.board), Member::Part(made.lid)];
    assert_eq!(stands, ["Case", "Main", "Lid"].into_iter().zip(members).collect::<Vec<_>>());
    assert_eq!(joints.len(), 2);
    let state = bench.rig.session.view().snapshot().assemblies.get(id).cloned().unwrap();
    assert!(state.placements.values().all(|placement| placement.translation == [0.0; 3]), "{state:?}");

    let snapshot = bench.rig.session.snapshot();
    assert_eq!(snapshot.undo.as_ref().unwrap().label, "Add case");
    bench.rig.session.undo(Actor::User, None).unwrap();
    assert_eq!(bench.project(), before);
}

#[test]
fn t_session_123_names_and_numbers_that_are_taken_stay_as_they_are() {
    let bench = Bench::new();
    let own = NumberEdit::Set { name: "case_screws".into(), formula: "4".into(), note: None };
    bench.rig.user(vec![Command::EditNumbers { edits: vec![own] }]).unwrap();
    bench.make();
    let other = bench.make_as(Actor::User, None, CaseChoices { wall: Some(3.0), ..CaseChoices::default() }).unwrap();

    let project = bench.project();
    assert_eq!(names(&project).0, ["Main case", "Main lid", "Main case 2", "Main lid 2"]);
    assert_eq!(names(&project).1, ["Main in its case", "Main in its case 2"]);
    let value = |name: &str| project.numbers.iter().find(|number| number.name == name).map(|number| number.value);
    assert_eq!([value("case_screws"), value("case_wall")], [Some(4.0), None]);
    assert_eq!([value("case2_wall"), value("case3_wall")], [Some(2.0), Some(3.0)]);
    assert_eq!(other.plan.sizes.wall, 3.0);
}

#[test]
fn t_session_123_an_agent_has_to_have_read_the_latest_revision() {
    let bench = Bench::new();
    let old = bench.rig.base();
    bench.rig.add_box("Something else", [10.0; 3]);
    let before = bench.rig.fingerprint();
    let make = |base| bench.make_as(Actor::Agent, base, CaseChoices::default());
    assert_eq!([code(make(None)), code(make(old))], [ErrorCode::InvalidArgs, ErrorCode::StaleRevision]);
    assert_eq!(bench.rig.fingerprint(), before);
    assert_eq!(make(bench.rig.base()).unwrap().outcome.failures, vec![]);
}

#[test]
fn t_session_123_nothing_is_left_of_a_case_that_is_refused() {
    let bench = Bench::new();
    let before = bench.rig.fingerprint();
    let low = CaseChoices { above: Some(3.0), ..CaseChoices::default() };
    let refused = bench.make_as(Actor::User, None, low.clone()).unwrap_err();
    assert_eq!((refused.code, refused.details["field"].as_str()), (ErrorCode::InvalidArgs, Some("above")));
    assert!(refused.message.contains("J1"), "{}", refused.message);
    assert_eq!(code(bench.plan(&low)), ErrorCode::InvalidArgs);

    let unknown =
        CaseRequest { actor: Actor::User, base_revision: None, board: BoardId::new(), choices: CaseChoices::default() };
    assert_eq!(code(bench.rig.session.make_case(unknown)), ErrorCode::NotFound);

    // One that is made in a transaction goes with it.
    let failed = bench.rig.session.transaction(Actor::Agent, bench.rig.base(), "Make and fail", |transaction| {
        let made = transaction.make_case(bench.board, &CaseChoices::default())?;
        assert_eq!(names(&transaction.view().snapshot().project).0, ["Main case", "Main lid"]);
        transaction.apply(vec![Command::DeletePart { part: made.case }, Command::DeletePart { part: made.case }])
    });
    assert_eq!(code(failed), ErrorCode::NotFound);
    assert_eq!(bench.rig.fingerprint(), before);

    let no_outline = vec![BoardEdit::SetOutline { outline: BoardOutline::None }];
    bench.rig.user(vec![Command::EditBoard { board: bench.board, edits: no_outline }]).unwrap();
    let reason = bench.rig.session.view().board_scene(bench.board).unwrap().unwrap_err();
    let refused = bench.plan(&CaseChoices::default()).unwrap_err();
    assert_eq!((refused.code, refused.message), (ErrorCode::InvalidArgs, reason));
}

#[test]
fn t_session_123_heights_count_on_both_sides_of_the_board() {
    let bench = Bench::with(None, |sample, _| {
        footprint(sample, "R_0603").height = Some(Length::from_um(12_000));
    });
    let plan = bench.suggested();
    assert!(
        plan.sizes.above >= 14.0 && plan.sizes.below == 13.0,
        "R1 stands on the board, R2 hangs below it: {plan:?}"
    );
}

#[test]
fn t_session_123_holes_come_from_footprints_and_from_the_edge() {
    let circle = Shape::Circle { center: Point::um(25_000, 5_000), radius: Length::from_um(1_600) };
    let bench = Bench::with(None, |_, board| {
        // KiCad's footprint for a screw stays one if somebody wants it in the bill of materials.
        Arc::make_mut(&mut board.loose[0]).presence = Presence::default();
        let BoardOutline::Own { shapes } = &mut board.outline else { panic!("it has an outline of its own") };
        shapes.push(circle);
    });
    let plan = bench.suggested();
    assert_eq!(plan.parts.iter().map(|part| part.count).collect::<Vec<_>>(), [5, 5], "{plan:?}");
    assert_eq!(plan.not_done, Vec::<String>::new());

    let made = bench.make();
    let places = bench.points(made.case, "Holes for M3 inserts outline");
    assert!(places.contains(&[25.0, 5.0]) && places.contains(&[46.0, 26.0]), "{places:?}");
}

#[test]
fn t_session_123_other_holes_are_for_no_screw() {
    let bench = Bench::with(None, |sample, board| {
        let screw = footprint(sample, "MountingHole_3.2mm_M3").clone();
        let (mut slot, mut wire, mut jack) = (screw.pads[0].clone(), screw.pads[0].clone(), screw.pads[0].clone());
        slot.hole = Some(Size::new(Length::from_um(3_200), Length::from_um(5_000)));
        wire.hole = Some(Size::square(Length::from_um(1_000)));
        jack.number = "1".into();
        let mut other = jack.clone();
        (other.number, other.at) = ("2".into(), Point::um(0, 4_000));
        other.hole = wire.hole;
        for (index, pads) in [vec![slot], vec![wire], vec![jack, other]].into_iter().enumerate() {
            let mut footprint = screw.clone();
            (footprint.id, footprint.name, footprint.pads) = (FootprintId::new(), format!("Other {index}"), pads);
            Arc::make_mut(&mut board.loose[index]).footprint = footprint.id;
            sample.footprints.push(Arc::new(footprint));
        }
    });
    let plan = bench.suggested();
    assert_eq!(plan.parts.iter().map(|part| part.count).collect::<Vec<_>>(), [1, 1], "only H4 is left: {plan:?}");
}

/// The opening of a plug in KiCad's library points down when it stands on the front.
#[test]
fn t_session_123_a_plug_on_the_back_opens_to_the_other_side() {
    for (side, is_upwards) in [(Side::Front, false), (Side::Back, true)] {
        let bench = Bench::with(None, |_, board| {
            // So narrow that the pins come to both long edges.
            let outline = Shape::Rectangle { from: Point::um(0, 12_200), to: Point::um(50_000, 17_800) };
            board.outline = BoardOutline::Own { shapes: vec![outline] };
            board.loose.clear();
            let pins = Arc::make_mut(&mut board.placements[2]);
            (pins.at, pins.side) = (Point::um(30_000, 15_000), side);
        });
        let made = bench.make();
        let points = bench.points(made.case, "Opening for J1 outline");
        let (up, down) = (points.iter().any(|at| at[1] > 18.0), points.iter().any(|at| at[1] < 12.0));
        assert_eq!((up, down), (is_upwards, !is_upwards), "{side:?}: {points:?}");
    }
}

fn is_guessed(plan: &CasePlan) -> bool {
    plan.not_done.contains(&"The height of J1 is a guess.".to_owned())
}

#[test]
fn t_session_123_a_plan_waits_for_the_shapes_that_are_loading() {
    let bench = Bench::with(Some(HEADER), |sample, _| footprint(sample, "Pins_1x02").height = None);
    let held = bench.rig.kernel.hold_next_shape();
    let plan = thread::scope(|scope| {
        let plan = scope.spawn(|| bench.suggested());
        held.wait();
        thread::sleep(Duration::from_millis(100));
        assert!(!plan.is_finished());
        held.release();
        plan.join().unwrap()
    });
    assert!(!is_guessed(&plan), "{plan:?}");

    // What does not load in time is a guess, and is called one.
    let bench = Bench::with(Some(HEADER), |sample, _| footprint(sample, "Pins_1x02").height = None);
    bench.rig.session.wait_for_shapes_at_most(Duration::from_millis(20));
    let held = bench.rig.kernel.hold_next_shape();
    let plan = bench.suggested();
    held.wait();
    assert!(is_guessed(&plan), "{plan:?}");
}
