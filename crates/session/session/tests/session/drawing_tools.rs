//! What the window asks while the user draws.

use std::sync::Arc;

use allsmith_doc_model::{BoardId, CircuitId, Command, ComponentId, PageId};
use allsmith_electronics_model::{
    Area, AreaFill, AreaId, AreaKind, Board, BoardEdit, CopperLayer, Label, LabelId, Layer, Length, NetName, PinUse,
    Point, Supply, SupplyId, Wire, WireId,
    testing::{Sample, track, via},
};
use allsmith_session::{
    Actor, BoardView, CircuitStep, DraftRequest, ErrorCode, PinName, SceneRequest, TrackPreview, TrackRequest,
    testing::samples::electronics,
};

use crate::common::{Rig, code};

const FRONT: CopperLayer = CopperLayer::FRONT;

/// R1 to R3 in a row, 10 mm apart, with `A` on their first pins and `B` on their second. A track of `A` leads from
/// R1 to a via in the middle of nowhere.
struct Bench {
    rig: Rig,
    sample: Sample,
    circuit: CircuitId,
    board: BoardId,
}

impl Bench {
    fn new() -> Self {
        let names = ["R1", "R2", "R3"];
        let sample = Sample::new().with("R", &names);
        let sample = sample.connect("A", &names.map(|name| (name, "1"))).connect("B", &names.map(|name| (name, "2")));
        let mut board = sample.board();
        board.tracks = track("A", FRONT, &[Point::um(9_175, 15_000), Point::um(9_175, 25_000)]);
        board.vias = vec![via("A", Point::um(9_175, 25_000))];
        Self::with(sample, board)
    }

    fn with(sample: Sample, board: Board) -> Self {
        let (circuit, id) = (sample.circuit.id, board.id);
        let rig = Rig::app();
        rig.user(electronics(&sample, board)).unwrap();
        Self { rig, sample, circuit, board: id }
    }

    fn component(&self, reference: &str) -> String {
        format!("component:{}", self.sample.id_of(reference))
    }

    fn preview(&self, request: &TrackRequest) -> TrackPreview {
        self.rig.session.view().preview_track(self.board, request).unwrap()
    }

    /// Whether the session takes the pieces as they are.
    fn is_laid(&self, preview: &TrackPreview) -> bool {
        let tracks = preview.tracks.iter().map(|track| (**track).clone()).collect();
        let vias = preview.via.iter().map(|via| (**via).clone()).collect();
        let edits = vec![BoardEdit::Lay { tracks, vias }];
        match self.rig.user(vec![Command::EditBoard { board: self.board, edits }]) {
            Ok(_) => true,
            Err(error) => {
                assert_eq!(error.code, ErrorCode::RuleBroken, "{error}");
                false
            }
        }
    }
}

fn request(start: Option<Point>, pointer: Point) -> TrackRequest {
    TrackRequest {
        start,
        pointer,
        layer: FRONT,
        shown: [Layer::Copper(FRONT), Layer::Copper(CopperLayer::BACK)].into_iter().collect(),
        next_layer: None,
        width: None,
        bend: Default::default(),
        grid: Length::from_um(100),
        reach: Length::from_um(100),
    }
}

#[test]
fn t_seam_40_a_previewed_track_is_laid_as_it_was_shown() {
    let bench = Bench::new();
    let begin = bench.preview(&request(None, Point::um(19_000, 15_100)));
    assert_eq!(begin.start.at, Point::um(19_175, 15_000), "the middle of the pad");
    assert!(
        begin.start.item.as_deref().is_some_and(|item| item.starts_with(&format!("pad:{}", bench.component("R2"))))
    );

    let shown = bench.preview(&request(Some(begin.start.at), Point::um(9_200, 25_100)));
    assert_eq!(shown.net, Some("A".into()));
    assert!(shown.end.item.as_deref().is_some_and(|item| item.starts_with("via:")), "{:?}", shown.end);
    assert!(bench.is_laid(&shown), "{:?}", shown.problems);
    let state = bench.rig.session.view().board(bench.board).unwrap();
    assert_eq!(state.board.tracks[1..], shown.tracks[..], "the same pieces");
    let open = state.open_connections.iter().filter(|open| open.net == "A".into());
    assert_eq!(open.count(), 1, "only R3 is still missing");
}

#[test]
fn t_seam_40_laying_is_refused_exactly_where_the_preview_was_red() {
    let bench = Bench::new();
    let start = Some(Point::um(19_175, 15_000));
    let (mut laid, mut refused) = (0, 0);
    for column in 0..12 {
        for row in 0..8 {
            let pointer = Point::um(200 + 4_300 * column, 300 + 4_100 * row);
            let next_layer = (column % 2 == 0).then_some(CopperLayer::BACK);
            let shown = bench.preview(&TrackRequest { next_layer, ..request(start, pointer) });
            let is_free = shown.problems.is_empty();
            assert_eq!(bench.is_laid(&shown), is_free, "to {pointer:?}: {:?}", shown.problems);
            if is_free {
                bench.rig.session.undo(Actor::User, None).unwrap();
                laid += 1;
            } else {
                let pieces: Vec<_> = shown.tracks.iter().map(|track| format!("track:{}", track.id)).collect();
                let via = shown.via.iter().map(|via| format!("via:{}", via.id));
                let pieces: Vec<_> = pieces.into_iter().chain(via).collect();
                assert!(shown.problems.iter().all(|problem| pieces.contains(&problem.items[0])));
                refused += 1;
            }
        }
    }
    assert!(laid > 20 && refused > 20, "{laid} laid, {refused} refused");
}

#[test]
fn a_track_needs_a_layer_that_the_board_has() {
    let bench = Bench::new();
    let inner: CopperLayer = "In1.Cu".parse().unwrap();
    let on = |layer, next_layer| TrackRequest { layer, next_layer, ..request(None, Point::ORIGIN) };
    for wrong in [on(inner, None), on(FRONT, Some(inner))] {
        let refused = bench.rig.session.view().preview_track(bench.board, &wrong).unwrap_err();
        assert_eq!((refused.code, &refused.details["field"]), (ErrorCode::InvalidArgs, &"layer".into()));
    }
    assert_eq!(
        code(bench.rig.session.view().preview_track(BoardId::new(), &request(None, Point::ORIGIN))),
        ErrorCode::NotFound
    );
}

#[test]
fn the_net_of_whatever_is_pointed_at() {
    let mut sample = Sample::new().with("R", &["R1", "R2"]).connect("A", &[("R1", "1")]);
    let r2 = sample.id_of("R2");
    let ground = sample.symbol("GND").id;
    // From pin 2 of R1 to pin 2 of R2, with a supply symbol in the middle.
    let [from, to] = [Point::um(25_400, 97_790), Point::um(50_800, 97_790)];
    let (wire, label, supply, unused) = (WireId::new(), LabelId::new(), SupplyId::new(), WireId::new());
    let page = sample.page();
    page.wires = vec![Arc::new(Wire { id: wire, from, to })];
    page.labels = vec![Arc::new(Label {
        id: label,
        net: "SDA".into(),
        at: Point::um(100_000, 50_800),
        turn: Default::default(),
    })];
    let at = Point::um(38_100, 97_790);
    page.supplies = vec![Arc::new(Supply {
        id: supply,
        symbol: ground,
        net: "GND".into(),
        at,
        turn: Default::default(),
        mirrored: false,
    })];
    let mut board = sample.board();
    board.tracks = track("GND", FRONT, &[Point::um(10_825, 15_000), Point::um(10_825, 12_000)]);
    board.vias = vec![via("GND", Point::um(10_825, 12_000))];
    let area = Area {
        id: AreaId::new(),
        name: String::new(),
        layers: [Layer::Copper(CopperLayer::BACK)].into_iter().collect(),
        outline: [[0, 0], [50_000, 0], [50_000, 30_000]].map(|[x, y]| Point::um(x, y)).into(),
        cutouts: Vec::new(),
        kind: AreaKind::Copper { net: Some("A".into()), priority: 0, fill: AreaFill::default() },
    };
    let (track, via, area_id) = (board.tracks[0].id, board.vias[0].id, area.id);
    board.areas.push(Arc::new(area));
    let page = sample.circuit.pages[0].id;
    let bench = Bench::with(sample, board);
    let r1 = bench.sample.id_of("R1");

    let on_page = SceneRequest::Page { circuit: bench.circuit, page };
    let on_board = SceneRequest::Board { board: bench.board, view: whole_board() };
    let pin = |component: ComponentId, number: &str| format!("pin:{component}:{number}");
    let cases = [
        (&on_page, pin(r1, "1"), Some("A")),
        (&on_page, pin(r1, "2"), Some("GND")),
        (&on_page, pin(r2, "1"), None),
        (&on_page, format!("wire:{wire}"), Some("GND")),
        (&on_page, format!("wire:{unused}"), None),
        (&on_page, format!("label:{label}"), Some("SDA")),
        (&on_page, format!("supply:{supply}"), Some("GND")),
        (&on_page, format!("unit:{r1}:1"), None),
        (&on_board, format!("pad:component:{r1}:0"), Some("A")),
        (&on_board, format!("pad:component:{r1}:7"), None),
        (&on_board, format!("track:{track}"), Some("GND")),
        (&on_board, format!("via:{via}"), Some("GND")),
        (&on_board, format!("area:{area_id}"), Some("A")),
        (&on_board, format!("component:{r1}"), None),
    ];
    for (place, item, expected) in cases {
        let net = bench.rig.session.view().net_of(place, &item).unwrap();
        assert_eq!(net, expected.map(NetName::from), "{item}");
    }
    assert_eq!(code(bench.rig.session.view().net_of(&on_board, &pin(r1, "1"))), ErrorCode::InvalidArgs);
    let elsewhere = SceneRequest::Page { circuit: CircuitId::new(), page: PageId::new() };
    assert_eq!(code(bench.rig.session.view().net_of(&elsewhere, &pin(r1, "1"))), ErrorCode::NotFound);
}

fn whole_board() -> BoardView {
    serde_json::from_str(r#"{ "layers": ["F.Cu", "B.Cu", "Edge.Cuts"] }"#).unwrap()
}

#[test]
fn a_pin_left_open_has_no_net() {
    let bench = Bench::new();
    let step = CircuitStep::LeaveOpen { pins: vec![PinName("R1.1".into())] };
    let request = DraftRequest {
        actor: Actor::User,
        base_revision: None,
        circuit: bench.circuit,
        steps: vec![step],
        label: None,
    };
    bench.rig.session.draft(request).unwrap();
    let circuit = bench.rig.session.view().circuit(bench.circuit).unwrap();
    let r1 = circuit.circuit.by_reference("R1").unwrap();
    assert_eq!(r1.pins["1"], PinUse::Unused);
    let on_page = SceneRequest::Page { circuit: bench.circuit, page: circuit.circuit.pages[0].id };
    assert_eq!(bench.rig.session.view().net_of(&on_page, &format!("pin:{}:1", r1.id)).unwrap(), None);
}
