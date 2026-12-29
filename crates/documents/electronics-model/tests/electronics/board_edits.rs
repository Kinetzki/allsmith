use std::sync::Arc;

use allsmith_doc_checks::DocError;
use allsmith_electronics_model::{
    testing::{Sample, every_board_item, every_circuit_item, track, via},
    *,
};

struct Bench {
    sample: Sample,
    board: Board,
}

impl Bench {
    /// Every kind of item on four layers, and a footprint for each component.
    fn full() -> Self {
        let mut sample = every_circuit_item();
        let footprint = sample.footprint("R_0603").id;
        for component in &mut sample.circuit.components {
            Arc::make_mut(component).footprint = Some(footprint);
        }
        Self { board: every_board_item(&sample), sample }
    }

    fn edited(&self, edits: &[BoardEdit]) -> Result<Board, DocError> {
        let result = apply::edited_board(&self.board, Some(&self.sample.circuit), self.sample.catalog(), edits);
        result.inspect(|board| check::board(board).unwrap())
    }

    fn field(&self, edit: BoardEdit) -> String {
        match self.edited(&[edit]).unwrap_err() {
            DocError::InvalidArgs { field, .. } => field,
            other => panic!("{other}"),
        }
    }
}

fn lay(tracks: Vec<Track>, vias: Vec<Via>) -> BoardEdit {
    BoardEdit::Lay { tracks, vias }
}

fn draw(loose: Vec<LooseFootprint>) -> BoardEdit {
    BoardEdit::Draw { areas: Vec::new(), texts: Vec::new(), drawings: Vec::new(), loose }
}

#[test]
fn copper_that_is_laid_again_takes_the_place_of_the_old() {
    let bench = Bench::full();
    let wider = Track { width: Length::from_um(500), ..Track::clone(&bench.board.tracks[0]) };
    let new = Track::clone(&track("SDA", CopperLayer::FRONT, &[Point::ORIGIN, Point::um(5_000, 0)])[0]);
    let larger = Via { diameter: Length::from_um(900), ..Via::clone(&bench.board.vias[0]) };
    let board = bench.edited(&[lay(vec![wider.clone(), new.clone()], vec![larger.clone()])]).unwrap();
    assert_eq!([&*board.tracks[0], &*board.tracks[2]], [&wider, &new]);
    assert_eq!((board.tracks.len(), &*board.vias[0], board.vias.len()), (3, &larger, 1));
    assert!(Arc::ptr_eq(&board.tracks[1], &bench.board.tracks[1]));

    let once_more =
        [lay(vec![new.clone()], vec![]), lay(vec![Track { layer: CopperLayer::BACK, ..new.clone() }], vec![])];
    assert_eq!(bench.edited(&once_more).unwrap().tracks[2].layer, CopperLayer::BACK);
    assert_eq!(bench.field(lay(vec![new.clone(), new], vec![])), "edits[0].tracks[1].id");
}

#[test]
fn everything_on_a_board_can_be_deleted_by_its_id() {
    let mut bench = Bench::full();
    Arc::make_mut(&mut bench.board.loose[0]).locked = false;
    let board = &bench.board;
    let all = BoardEdit::Delete {
        tracks: board.tracks.iter().map(|item| item.id).collect(),
        vias: board.vias.iter().map(|item| item.id).collect(),
        areas: board.areas.iter().map(|item| item.id).collect(),
        texts: board.texts.iter().map(|item| item.id).collect(),
        drawings: board.drawings.iter().map(|item| item.id).collect(),
        loose: board.loose.iter().map(|item| item.id).collect(),
    };
    let empty = bench.edited(&[all]).unwrap();
    assert_eq!(empty.nets().count(), board.rules.classes[0].nets.len(), "only the net class still names nets");
    assert_eq!((empty.texts.len(), empty.loose.len(), &empty.placements), (0, 0, &board.placements));

    let (vias, areas, texts, drawings, loose) = Default::default();
    let unknown = BoardEdit::Delete { tracks: vec![TrackId::new()], vias, areas, texts, drawings, loose };
    assert!(matches!(bench.edited(&[unknown]), Err(DocError::NotFound { what: "track", .. })));
}

#[test]
fn areas_texts_and_drawings_are_added_and_changed() {
    let bench = Bench::full();
    let mut area = Area::clone(&bench.board.areas[0]);
    area.outline = vec![Point::ORIGIN, Point::um(5_000, 0), Point::um(5_000, 5_000)];
    area.cutouts.clear();
    let new = Area { id: AreaId::new(), ..area.clone() };
    let mut text = BoardText::clone(&bench.board.texts[0]);
    text.text.text = "Rev B".into();
    let drawing = BoardDrawing { net: None, ..BoardDrawing::clone(&bench.board.drawings[1]) };
    let edit = |areas: Vec<Area>| BoardEdit::Draw {
        areas,
        texts: vec![text.clone()],
        drawings: vec![drawing.clone()],
        loose: Vec::new(),
    };
    let board = bench.edited(&[edit(vec![area.clone(), new.clone()])]).unwrap();
    assert_eq!([&*board.areas[0], &*board.areas[2]], [&area, &new]);
    assert_eq!((&*board.texts[0], &*board.drawings[1]), (&text, &drawing));

    let flat = Area { outline: vec![Point::ORIGIN; 3], ..area.clone() };
    assert!(bench.field(edit(vec![area, flat])).starts_with("edits[0].areas[1]"));
}

#[test]
fn t_elec_06_what_is_locked_stays_where_it_is_until_it_is_unlocked() {
    let bench = Bench::full();
    let (loose, placed) = (LooseFootprint::clone(&bench.board.loose[0]), &bench.board.placements[1]);
    assert!(loose.locked && placed.locked);
    let reference = |edit: BoardEdit| match bench.edited(&[edit]) {
        Err(DocError::Locked { reference }) => reference,
        other => panic!("{other:?}"),
    };
    let moves: [fn(&mut Placement); 3] = [
        |placement| placement.at = Point::ORIGIN,
        |placement| placement.angle = Angle::ZERO,
        |placement| placement.side = Side::Front,
    ];
    for change in moves {
        let mut placement = Placement::clone(placed);
        change(&mut placement);
        assert_eq!(reference(BoardEdit::Place { placement }), "r_2");
    }
    assert_eq!(reference(BoardEdit::TakeOff { components: vec![placed.component] }), "r_2");
    assert_eq!(reference(draw(vec![LooseFootprint { at: Point::ORIGIN, ..loose.clone() }])), "the footprint");
    let (tracks, vias, areas, texts, drawings) = Default::default();
    let delete = BoardEdit::Delete { tracks, vias, areas, texts, drawings, loose: vec![loose.id] };
    assert_eq!(reference(delete.clone()), "the footprint");

    let free = LooseFootprint { locked: false, ..loose.clone() };
    let moved = LooseFootprint { at: Point::ORIGIN, ..free.clone() };
    assert_eq!(*bench.edited(&[draw(vec![free.clone()]), draw(vec![moved.clone()])]).unwrap().loose[0], moved);
    assert!(bench.edited(&[draw(vec![free]), delete]).unwrap().loose.is_empty());
    let unlocked = Placement { locked: false, ..Placement::clone(placed) };
    let off = BoardEdit::TakeOff { components: vec![placed.component] };
    let board = bench.edited(&[BoardEdit::Place { placement: unlocked }, off.clone(), off]).unwrap();
    assert_eq!(board.placements.len(), 1, "taking it off once more changes nothing");
}

#[test]
fn the_pads_of_a_loose_footprint_are_those_it_has() {
    let bench = Bench::full();
    let mut loose = LooseFootprint { locked: false, ..LooseFootprint::clone(&bench.board.loose[0]) };
    loose.pads.insert("2".into(), "GND".into());
    assert!(bench.edited(&[draw(vec![loose.clone()])]).is_ok());
    loose.pads.insert("3".into(), "GND".into());
    let unknown = bench.edited(&[draw(vec![loose.clone()])]);
    assert_eq!(unknown, Err(DocError::NotFound { what: "pad", id: "3".into() }));
    loose.footprint = FootprintId::new();
    assert!(matches!(bench.edited(&[draw(vec![loose])]), Err(DocError::NotFound { what: "footprint", .. })));
}

#[test]
fn layers_only_vanish_when_no_track_or_via_needs_them() {
    let mut bench = Bench::full();
    let layers = |copper_layers| BoardEdit::SetLayers {
        copper_layers,
        thickness: Length::from_um(1_000),
        copper_thickness: CopperThickness::USUAL,
    };
    let board = bench.edited(&[layers(2)]).unwrap();
    assert_eq!((board.copper_layers, board.thickness), (2, Length::from_um(1_000)));
    assert_eq!(bench.field(layers(3)), "edits[0].copper_layers");

    let inner = CopperLayer::inner(1).unwrap();
    bench.board.tracks.extend(track("SDA", inner, &[Point::ORIGIN, Point::um(5_000, 0), Point::um(5_000, 5_000)]));
    bench.board.vias.push(Arc::new(Via { to: inner, ..Via::clone(&via("SDA", Point::ORIGIN)) }));
    let refused = bench.edited(&[layers(2)]).unwrap_err().to_string();
    assert!(refused.contains("2 track pieces and 1 vias need a layer"), "{refused}");
    assert!(bench.edited(&[layers(6)]).is_ok());
}

#[test]
fn rules_and_openings_are_replaced_as_a_whole() {
    let bench = Bench::full();
    let mut rules = bench.board.rules.clone();
    rules.minimum.clearance = Length::from_um(150);
    rules.classes[0].nets.push("GND".into());
    let openings = Openings { mask_margin: Length::from_um(50), covers_vias: [true, false], ..Openings::default() };
    let edits = [BoardEdit::SetRules { rules: rules.clone() }, BoardEdit::SetOpenings { openings }];
    let board = bench.edited(&edits).unwrap();
    assert_eq!((&board.rules, board.openings), (&rules, openings));

    rules.classes.push(NamedClass { name: "Signal".into(), nets: vec!["GND".into()], ..rules.classes[0].clone() });
    assert_eq!(bench.field(BoardEdit::SetRules { rules: rules.clone() }), "edits[0].rules.classes[1].nets");
    rules.classes[1] = NamedClass { name: "Default".into(), nets: Vec::new(), ..rules.classes[1].clone() };
    assert_eq!(bench.field(BoardEdit::SetRules { rules }), "edits[0].rules.classes[1].name");
    let openings = Openings { mask_margin: Length::from_um(2_000_000), ..openings };
    assert_eq!(bench.field(BoardEdit::SetOpenings { openings }), "edits[0].openings.mask_margin");
}
