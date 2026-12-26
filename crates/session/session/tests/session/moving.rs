//! What the user moves on a board, and what the window hears of it on the way.

use std::{slice, sync::Arc};

use allsmith_doc_model::BoardId;
use allsmith_electronics_model::{
    Angle, Area, AreaId, AreaKind, Board, BoardDrawing, BoardText, Caption, CopperLayer, Forbidden, Layer,
    LayerDrawing, LayerText, Length, LooseFootprint, LooseId, MarkId, Motion, Placement, Point, Presence, Shape, Side,
    TextPlace, TextStyle,
    testing::{Sample, track, via},
};
use allsmith_electronics_state::FootprintOwner;
use allsmith_session::{
    Actor, ChangeOutcome, ErrorCode, Lifted, LooseLine, MoveRequest, SessionError, testing::samples::electronics,
};

use crate::common::{Rig, code};

/// R1 to R3 in a row, 10 mm apart, with `A` on their first pins and `B` on their second. A track of `A` leads from
/// R1 to a via in the middle of nowhere. Of all else that can be moved there is one of each kind.
struct Bench {
    rig: Rig,
    sample: Sample,
    board: Board,
}

impl Bench {
    fn new() -> Self {
        Self::with(|_| {})
    }

    fn with(adapt: impl FnOnce(&mut Board)) -> Self {
        let names = ["R1", "R2", "R3"];
        let sample = Sample::new().with("R", &names);
        let sample = sample.connect("A", &names.map(|name| (name, "1"))).connect("B", &names.map(|name| (name, "2")));
        let mut board = sample.board();
        board.tracks = track("A", CopperLayer::FRONT, &[Point::um(9_175, 15_000), Point::um(9_175, 25_000)]);
        board.vias = vec![via("A", Point::um(9_175, 25_000))];
        board.loose.push(Arc::new(LooseFootprint {
            id: LooseId::new(),
            reference: "H1".into(),
            value: String::new(),
            footprint: sample.footprint("Pins_1x02").id,
            at: Point::um(40_000, 5_000),
            angle: Angle::from_degrees(90),
            side: Side::Front,
            locked: false,
            fitted: true,
            presence: Presence::default(),
            pads: Default::default(),
            reference_text: None,
            value_text: None,
        }));
        board.areas.push(Arc::new(Area {
            id: AreaId::new(),
            name: "Antenna".into(),
            layers: [Layer::Copper(CopperLayer::BACK)].into_iter().collect(),
            outline: [[42_000, 20_000], [48_000, 20_000], [48_000, 28_000]].map(|[x, y]| Point::um(x, y)).into(),
            cutouts: Vec::new(),
            kind: AreaKind::Keepout { forbids: Forbidden { tracks: true, ..Forbidden::default() } },
        }));
        let place =
            TextPlace { at: Point::um(5_000, 3_000), angle: Angle::ZERO, style: TextStyle::BOARD, hidden: false };
        let text = LayerText { layer: "F.SilkS".parse().unwrap(), text: "5 V".into(), place };
        board.texts.push(Arc::new(BoardText { id: MarkId::new(), text }));
        let shape = Shape::Circle { center: Point::um(30_000, 5_000), radius: Length::from_um(1_000) };
        let layer = "F.SilkS".parse().unwrap();
        let drawing = LayerDrawing { layer, shape, width: Length::from_um(150), filled: false };
        board.drawings.push(Arc::new(BoardDrawing { id: MarkId::new(), drawing, net: None }));
        adapt(&mut board);
        let rig = Rig::app();
        rig.user(electronics(&sample, board.clone())).unwrap();
        Self { rig, sample, board }
    }

    fn component(&self, reference: &str) -> String {
        format!("component:{}", self.sample.id_of(reference))
    }

    fn lift(&self, items: &[String]) -> Result<Lifted, SessionError> {
        self.rig.session.view().lift(self.board.id, items)
    }

    fn go(&self, items: &[String], motion: Motion) -> Result<ChangeOutcome, SessionError> {
        self.rig.session.move_on_board(MoveRequest {
            actor: Actor::User,
            base_revision: None,
            board: self.board.id,
            items: items.to_vec(),
            motion,
            label: None,
        })
    }

    fn now(&self) -> Board {
        Board::clone(&self.rig.session.view().board(self.board.id).unwrap().board)
    }

    /// Where a text of a footprint stands on the board. `owner` is the footprint by its name.
    fn text(&self, caption: Caption, owner: &str) -> TextPlace {
        let state = self.rig.session.view().board(self.board.id).unwrap();
        let footprint = state.footprints.iter().find(|footprint| footprint.owner.to_string() == owner);
        footprint.unwrap().caption(caption).place
    }
}

fn by(x: i64, y: i64) -> Motion {
    Motion { by: Point::um(x, y), ..Motion::default() }
}

#[test]
fn t_boardui_01_lines_follow_what_is_lifted() {
    let bench = Bench::new();
    let resting = bench.rig.session.view().board(bench.board.id).unwrap().open_connections.len();
    assert_eq!(resting, 4, "R2 and R3, with two pins each");

    let first = bench.lift(&[bench.component("R1")]).unwrap();
    assert_eq!((first.at, first.middle), (Point::um(10_000, 15_000), Point::um(10_000, 15_000)));
    assert_eq!(first.lines.len(), 5, "R1 has left its track");
    let moving: Vec<_> = first.lines.iter().filter(|line| line.moves != [false, false]).collect();
    assert_eq!(moving.len(), 2, "one from each of its pads, for the track keeps the line to R2: {first:?}");
    assert!(moving.iter().all(|line| line.moves != [true, true]));

    let two = bench.lift(&[bench.component("R3"), bench.component("R2")]).unwrap();
    assert_eq!((two.at, two.middle), (Point::um(30_000, 15_000), Point::um(25_000, 15_000)));
    let between = |line: &&LooseLine| line.moves == [true, true];
    assert_eq!(two.lines.iter().filter(between).count(), 2, "between the two: {two:?}");
}

#[test]
fn t_boardui_01_whatever_moves_together_is_one_undo_step() {
    let bench = Bench::new();
    let before = bench.now();
    let items = [
        bench.component("R2"),
        format!("loose:{}", before.loose[0].id),
        format!("area:{}", before.areas[0].id),
        format!("text:{}", before.texts[0].id),
        format!("drawing:{}", before.drawings[0].id),
        bench.component("R2"),
    ];
    let around = bench.lift(&items).unwrap().middle;
    let motion = Motion { around, turn: Angle::from_degrees(90), flipped: true, by: Point::um(1_000, -500) };
    bench.go(&items, motion).unwrap();

    let after = bench.now();
    let place = |board: &Board, reference: &str| board.placement(bench.sample.id_of(reference)).unwrap().clone();
    assert_eq!(*place(&after, "R2"), motion.placement(&place(&before, "R2")));
    assert_eq!(*after.loose[0], motion.loose(&before.loose[0]));
    assert_eq!(*after.areas[0], motion.area(&before.areas[0], 2));
    assert_eq!(*after.texts[0], motion.text(&before.texts[0], 2));
    assert_eq!(*after.drawings[0], motion.drawing(&before.drawings[0], 2));
    assert_eq!((place(&after, "R1"), &after.tracks), (place(&before, "R1"), &before.tracks), "the rest stays");
    assert_eq!(bench.rig.session.snapshot().undo.as_ref().unwrap().label, "Move on board");

    bench.rig.session.undo(Actor::User, None).unwrap();
    assert_eq!(bench.now(), before);
}

#[test]
fn one_locked_thing_keeps_the_others_where_they_are() {
    let bench = Bench::with(|board| Arc::make_mut(&mut board.placements[1]).locked = true);
    let items = [bench.component("R1"), bench.component("R2")];
    let before = bench.rig.fingerprint();
    for refused in [bench.lift(&items).map(drop), bench.go(&items, by(1_000, 0)).map(drop)] {
        let refused = refused.unwrap_err();
        assert_eq!((refused.code, &refused.details["reference"]), (ErrorCode::Locked, &"R2".into()));
    }
    assert_eq!(bench.rig.fingerprint(), before);
    bench.go(&items[..1], by(1_000, 0)).unwrap();
}

#[test]
fn t_session_36_texts_are_moved_without_their_component_even_if_it_is_locked() {
    let bench = Bench::with(|board| Arc::make_mut(&mut board.placements[1]).locked = true);
    let before = bench.now();
    let (r2, h1) = (bench.component("R2"), format!("loose:{}", before.loose[0].id));
    let moving = [(Caption::Value, &r2), (Caption::Reference, &r2), (Caption::Reference, &h1)];
    let items = moving.map(|(caption, owner)| format!("{caption}:{owner}"));
    let stood = moving.map(|(caption, owner)| bench.text(caption, owner));
    let lifted = bench.lift(&items).unwrap();
    assert_eq!(lifted.at, stood[0].at);

    let motion = Motion { around: lifted.middle, turn: Angle::from_degrees(90), ..by(1_000, -500) };
    bench.go(&items, motion).unwrap();
    for ((caption, owner), stood) in moving.into_iter().zip(stood) {
        let stands = bench.text(caption, owner);
        assert!(stands.at.distance(motion.point(stood.at)) <= 2.0, "{caption} of {owner}: {stands:?}");
        assert_eq!(stands.angle, TextPlace { angle: stood.angle + motion.turn, ..stood }.upright().angle);
    }
    let after = bench.now();
    let without_texts = |place: &Placement| Placement { reference_text: None, value_text: None, ..*place };
    assert!(after.placements.iter().zip(&before.placements).all(|(now, then)| without_texts(now) == **then));
    assert_eq!((after.loose[0].at, after.loose[0].value_text), (before.loose[0].at, None));

    bench.rig.session.undo(Actor::User, None).unwrap();
    assert_eq!(bench.now(), before);
}

#[test]
fn t_session_36_a_text_goes_along_with_its_component_once() {
    let bench = Bench::new();
    let id = bench.sample.id_of("R1");
    let r1 = bench.component("R1");
    let before = bench.now().placement(id).unwrap().clone();
    let motion = Motion { flipped: true, around: before.at, ..by(2_000, 1_000) };
    bench.go(&[format!("reference:{r1}"), r1.clone(), format!("value:{r1}")], motion).unwrap();
    assert_eq!(**bench.now().placement(id).unwrap(), motion.placement(&before));

    let moved = by(0, 3_000);
    bench.go(&[format!("reference:{r1}")], moved).unwrap();
    let stood = bench.text(Caption::Reference, &r1);
    let further = by(-4_000, 0);
    bench.go(slice::from_ref(&r1), further).unwrap();
    assert_eq!(bench.text(Caption::Reference, &r1), TextPlace { at: further.point(stood.at), ..stood });
}

#[test]
fn t_session_36_a_text_alone_keeps_its_side_and_never_leaves_a_component_beside_the_board() {
    let bench = Bench::with(|board| board.placements.truncate(2));
    let (r1, r3) = (bench.component("R1"), bench.component("R3"));
    let before = bench.rig.fingerprint();
    let flip = Motion { flipped: true, ..Motion::default() };
    assert_eq!(code(bench.go(&[format!("reference:{r1}")], flip)), ErrorCode::InvalidArgs);
    let beside = [format!("value:{r3}")];
    let refused = [bench.lift(&beside).map(drop), bench.go(&beside, by(1_000, 0)).map(drop)];
    for refused in refused.map(Result::unwrap_err) {
        assert_eq!(refused.code, ErrorCode::InvalidArgs);
        assert!(refused.message.contains("R3"), "{}", refused.message);
    }
    let unknown = format!("reference:loose:{}", LooseId::new());
    assert_eq!(code(bench.lift(slice::from_ref(&unknown))), ErrorCode::NotFound);
    assert_eq!(code(bench.go(&[unknown], by(1_000, 0))), ErrorCode::NotFound);
    assert_eq!(bench.rig.fingerprint(), before);
}

#[test]
fn a_component_beside_the_board_gets_its_place_by_being_moved() {
    let bench = Bench::with(|board| board.placements.truncate(2));
    let id = bench.sample.id_of("R3");
    let state = bench.rig.session.view().board(bench.board.id).unwrap();
    let shown = state.footprint(FootprintOwner::Component(id)).unwrap();
    assert!(!shown.is_placed);
    assert_eq!(bench.lift(&[bench.component("R3")]).unwrap().at, shown.at);

    let goal = Point::um(30_000, 20_000);
    bench.go(&[bench.component("R3")], Motion { by: goal - shown.at, ..Motion::default() }).unwrap();
    let placed = bench.now().placement(id).unwrap().clone();
    assert_eq!((placed.at, placed.angle, placed.side, placed.locked), (goal, shown.angle, shown.side, false));
}

#[test]
fn a_motion_that_leads_nowhere_makes_no_step() {
    let bench = Bench::new();
    let before = bench.rig.fingerprint();
    let nowhere = Motion { around: Point::um(5_000, 5_000), ..Motion::default() };
    let r1 = bench.component("R1");
    for outcome in [bench.go(&[r1], nowhere), bench.go(&[], by(1_000, 0))] {
        assert_eq!(outcome.unwrap().revision, bench.rig.revision());
    }
    assert_eq!(bench.rig.fingerprint(), before);
}

#[test]
fn t_session_45_an_agent_also_takes_tracks_and_vias_along_unless_that_breaks_a_rule() {
    let bench = Bench::new();
    let before = bench.now();
    let (track, via) = (&before.tracks[0], &before.vias[0]);
    let items = [bench.component("R1"), format!("track:{}", track.id), format!("via:{}", via.id)];
    let go = |base_revision: Option<u64>, motion: Motion| {
        let (board, items) = (bench.board.id, items.to_vec());
        let request = MoveRequest { actor: Actor::Agent, base_revision, board, items, motion, label: None };
        bench.rig.session.move_on_board(request)
    };
    let now = Some(bench.rig.revision());
    let motion = Motion { around: Point::um(10_000, 15_000), turn: Angle::from_degrees(180), ..by(0, 2_000) };
    go(now, motion).unwrap();
    let after = bench.now();
    assert_eq!((&*after.tracks[0], &*after.vias[0]), (&motion.track(track, 2), &motion.via(via, 2)));
    let r1 = bench.sample.id_of("R1");
    assert_eq!(**after.placement(r1).unwrap(), motion.placement(before.placement(r1).unwrap()));
    assert_eq!(code(go(now, motion)), ErrorCode::StaleRevision);
    bench.rig.session.undo(Actor::User, None).unwrap();
    assert_eq!(bench.now(), before);

    // Onto R2, whose pin on the right belongs to another net.
    let state = bench.rig.fingerprint();
    let refused = go(Some(bench.rig.revision()), by(11_650, 0)).unwrap_err();
    assert_eq!(refused.code, ErrorCode::RuleBroken, "{refused}");
    for item in &items[1..] {
        assert_eq!(code(bench.go(slice::from_ref(item), by(0, 1_000))), ErrorCode::InvalidArgs, "{item}");
    }
    assert_eq!(bench.rig.fingerprint(), state);
}

#[test]
fn t_session_45_what_is_locked_or_with_the_router_stays_for_agents_as_well() {
    let bench = Bench::with(|board| Arc::make_mut(&mut board.placements[0]).locked = true);
    let before = bench.rig.fingerprint();
    let track = format!("track:{}", bench.board.tracks[0].id);
    let go = |items: &[String]| {
        let (board, items) = (bench.board.id, items.to_vec());
        let base_revision = Some(bench.rig.revision());
        let motion = by(0, 1_000);
        let request = MoveRequest { actor: Actor::Agent, base_revision, board, items, motion, label: None };
        code(bench.rig.session.move_on_board(request))
    };
    assert_eq!(go(&[track.clone(), bench.component("R1")]), ErrorCode::Locked);
    let revision = Some(bench.rig.revision());
    let reserved = bench.rig.session.reserve(Actor::User, revision, bench.board.id).unwrap();
    assert_eq!(go(&[track]), ErrorCode::BoardBusy);
    drop(reserved);
    assert_eq!(bench.rig.fingerprint(), before);
}

#[test]
fn what_cannot_be_moved_is_refused() {
    let bench = Bench::new();
    let r1 = bench.component("R1");
    let cases = [
        (format!("track:{}", bench.board.tracks[0].id), ErrorCode::InvalidArgs),
        (format!("via:{}", bench.board.vias[0].id), ErrorCode::InvalidArgs),
        (format!("pad:{r1}:0"), ErrorCode::InvalidArgs),
        ("wire:1".into(), ErrorCode::InvalidArgs),
        (format!("text:{}", MarkId::new()), ErrorCode::NotFound),
    ];
    for (item, expected) in cases {
        let items = [r1.clone(), item];
        assert_eq!(code(bench.lift(&items)), expected, "{items:?}");
        assert_eq!(code(bench.go(&items, by(1_000, 0))), expected, "{items:?}");
    }
    assert_eq!(code(bench.lift(&[])), ErrorCode::InvalidArgs);
    assert_eq!(code(bench.rig.session.view().lift(BoardId::new(), &[r1])), ErrorCode::NotFound);
    assert_eq!(bench.now(), bench.board);
}
