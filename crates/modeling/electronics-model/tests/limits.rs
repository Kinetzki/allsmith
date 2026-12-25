use std::{iter, sync::Arc};

use allsmith_doc_checks::DocError;
use allsmith_electronics_model::{
    limits::{MAX_AREAS, MAX_COMPONENTS, MAX_PAGES, MAX_TRACKS, MAX_VIAS},
    testing::{Sample, every_board_item, every_circuit_item, via},
    *,
};

fn wrong_field<T: std::fmt::Debug>(result: Result<T, DocError>) -> String {
    match result.unwrap_err() {
        DocError::InvalidArgs { field, .. } => field,
        other => panic!("{other}"),
    }
}

fn limit<T: std::fmt::Debug>(result: Result<T, DocError>) -> (&'static str, usize) {
    match result.unwrap_err() {
        DocError::LimitReached { what, limit } => (what, limit),
        other => panic!("{other}"),
    }
}

fn track(change: impl FnOnce(&mut Track)) -> BoardEdit {
    let mut track = Track {
        id: TrackId::new(),
        net: Some("SDA".into()),
        layer: CopperLayer::FRONT,
        width: Length::from_um(200),
        from: Point::ORIGIN,
        to: Point::um(1000, 0),
    };
    change(&mut track);
    BoardEdit::Lay { tracks: vec![track], vias: Vec::new() }
}

#[test]
fn t_elec_03_a_value_out_of_range_is_named_with_its_field() {
    let sample = Sample::new().with("R", &["R1"]);
    let mut board = sample.board();
    let edit = |edit: BoardEdit| apply::edited_board(&board, Some(&sample.circuit), sample.catalog(), &[edit]);
    let far = Point::um(2_000_000, 0);
    let deep = |change: fn(&mut Via)| {
        let mut via = Via::clone(&via("SDA", Point::ORIGIN));
        change(&mut via);
        BoardEdit::Lay { tracks: Vec::new(), vias: vec![via] }
    };
    let cases = [
        (track(|track| track.width = Length::ZERO), "edits[0].tracks[0].width"),
        (track(|track| track.to = far), "edits[0].tracks[0].to"),
        (track(|track| track.net = Some("".into())), "edits[0].tracks[0].net"),
        (deep(|via| via.hole = via.diameter), "edits[0].vias[0].hole"),
        (deep(|via| via.to = via.from), "edits[0].vias[0].to"),
        (deep(|via| via.at = Point::um(0, -2_000_000)), "edits[0].vias[0].at"),
    ];
    for (wrong, field) in cases {
        assert_eq!(wrong_field(edit(wrong)), field);
    }
    let placement = Placement { at: far, ..Placement::clone(&board.placements[0]) };
    assert_eq!(wrong_field(edit(BoardEdit::Place { placement })), "edits[0].placement.at");

    for copper_layers in [0, 1, 3, 34] {
        board.copper_layers = copper_layers;
        assert_eq!(wrong_field(check::board(&board)), "copper_layers");
    }
    let mut page = Page::new(PageId::new(), "Page 2");
    page.size.height = Length::ZERO;
    let added = apply::edited_circuit(&sample.circuit, sample.catalog(), &[CircuitEdit::AddPage { page }]);
    assert_eq!(wrong_field(added), "edits[0].page.size");
}

#[test]
fn t_elec_03_a_refusal_says_whether_zero_is_allowed() {
    let sample = Sample::new().with("R", &["R1"]);
    let footprint = |height| Footprint { height: Some(height), ..Footprint::clone(&sample.footprints[0]) };
    assert_eq!(check::footprint(&footprint(Length::ZERO)), Ok(()));
    for height in [Length::from_nm(-1), Length::from_um(1_000_001)] {
        let reason = "must be from 0 to 1000 mm".to_owned();
        assert_eq!(check::footprint(&footprint(height)), Err(DocError::InvalidArgs { field: "height".into(), reason }));
    }
}

#[test]
fn t_elec_03_a_rule_asks_for_100_mm_at_most() {
    let sample = every_circuit_item();
    let whole = every_board_item(&sample);
    let changed = |change: &dyn Fn(&mut Board)| {
        let mut board = whole.clone();
        change(&mut board);
        check::board(&board)
    };
    let of_area = |board: &mut Board, value| {
        let is_copper = |area: &&mut Arc<Area>| matches!(area.kind, AreaKind::Copper { .. });
        let area = Arc::make_mut(board.areas.iter_mut().find(is_copper).unwrap());
        let AreaKind::Copper { fill, .. } = &mut area.kind else { unreachable!() };
        fill.clearance = value;
    };
    let most = Length::from_um(100_000);
    let more = most + Length::from_nm(1);
    assert!(changed(&|board| board.rules.minimum.clearance = most).is_ok());
    assert!(changed(&|board| of_area(board, most)).is_ok());
    assert_eq!(wrong_field(changed(&|board| board.rules.minimum.clearance = more)), "rules.minimum.clearance");
    assert_eq!(wrong_field(changed(&|board| board.rules.default.clearance = more)), "rules.default.clearance");
    assert_eq!(
        wrong_field(changed(&|board| board.rules.default.track_width = Length::ZERO)),
        "rules.default.track_width"
    );
    let field = wrong_field(changed(&|board| of_area(board, more)));
    assert!(field.starts_with("areas[") && field.ends_with("].kind.fill.clearance"), "{field}");
}

#[test]
fn t_elec_03_what_is_no_number_does_not_even_become_a_length() {
    for wrong in [f64::NAN, f64::INFINITY, -1e300] {
        assert!(Length::try_from(wrong).is_err() && Point::try_from([0.0, wrong]).is_err(), "{wrong}");
        assert!(Angle::try_from(wrong).is_err() && Ratio::try_from(wrong).is_err(), "{wrong}");
    }
    let text = serde_json::to_string(&track(|_| ())).unwrap();
    for wrong in ["null", "\"0.2\"", "1e999"] {
        let text = text.replacen("\"width\":0.2", &format!("\"width\":{wrong}"), 1);
        assert!(serde_json::from_str::<BoardEdit>(&text).is_err(), "{text}");
    }
}

/// The page of a schematic can be larger than a board: KiCad's A0 is.
#[test]
fn pages_reach_further_than_boards() {
    let sample = Sample::new();
    let mut page = Page::new(PageId::new(), "Page 2");
    page.size = Size::new(Length::from_um(1_189_000), Length::from_um(841_000));
    page.wires = vec![Arc::new(Wire { id: WireId::new(), from: Point::ORIGIN, to: Point::um(1_180_000, 0) })];
    let edits = [CircuitEdit::AddPage { page }];
    assert!(apply::edited_circuit(&sample.circuit, sample.catalog(), &edits).is_ok());
}

/// So many that one more is over the limit. They are the same item, because telling them apart comes later.
fn full<T: Clone>(item: T, limit: usize) -> Vec<T> {
    iter::repeat_n(item, limit).collect()
}

#[test]
fn t_elec_09_a_circuit_at_its_limit_takes_nothing_more() {
    let sample = Sample::new().with("R", &["R1"]);
    let edited = |circuit: &Circuit, edit| apply::edited_circuit(circuit, sample.catalog(), &[edit]);
    let mut circuit = sample.circuit.clone();
    circuit.components = full(Arc::clone(&circuit.components[0]), MAX_COMPONENTS);
    let one_more = CircuitEdit::AddComponent { component: sample.component("R", "") };
    assert_eq!(limit(edited(&circuit, one_more)), ("components", MAX_COMPONENTS));
    assert_eq!(circuit.components.len(), MAX_COMPONENTS);

    let mut circuit = sample.circuit.clone();
    circuit.pages = full(Arc::clone(&circuit.pages[0]), MAX_PAGES);
    let one_more = CircuitEdit::AddPage { page: Page::new(PageId::new(), "One more") };
    assert_eq!(limit(edited(&circuit, one_more)), ("pages", MAX_PAGES));
}

#[test]
fn t_elec_09_a_board_at_its_limit_takes_nothing_more() {
    let sample = every_circuit_item();
    let board = every_board_item(&sample);
    let edited = |board: &Board, edit| apply::edited_board(board, Some(&sample.circuit), sample.catalog(), &[edit]);
    let tracks = Board { tracks: full(Arc::clone(&board.tracks[0]), MAX_TRACKS), ..board.clone() };
    assert_eq!(limit(edited(&tracks, track(|_| ()))), ("track pieces", MAX_TRACKS));
    let vias = Board { vias: full(Arc::clone(&board.vias[0]), MAX_VIAS), ..board.clone() };
    let one_more = Via::clone(&via("SDA", Point::ORIGIN));
    let one_more = BoardEdit::Lay { tracks: Vec::new(), vias: vec![one_more] };
    assert_eq!(limit(edited(&vias, one_more)), ("vias", MAX_VIAS));
    let areas = Board { areas: full(Arc::clone(&board.areas[0]), MAX_AREAS + 1), ..board };
    assert_eq!(limit(check::board(&areas)), ("areas", MAX_AREAS));
}
