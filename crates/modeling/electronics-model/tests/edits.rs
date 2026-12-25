use std::sync::Arc;

use allsmith_doc_checks::DocError;
use allsmith_electronics_model::{
    testing::{Sample, every_board_item},
    *,
};

fn edited(sample: &Sample, edits: &[CircuitEdit]) -> Result<Circuit, DocError> {
    apply::edited_circuit(&sample.circuit, sample.catalog(), edits)
}

fn added(sample: &Sample, component: Component) -> Result<Circuit, DocError> {
    edited(sample, &[CircuitEdit::AddComponent { component }])
}

fn last_reference(circuit: &Circuit) -> &str {
    &circuit.components.last().unwrap().reference
}

#[test]
fn t_elec_01_a_new_component_gets_the_first_free_number() {
    let sparse = Sample::new().with("R", &["R1", "R3"]);
    assert_eq!(last_reference(&added(&sparse, sparse.component("R", "")).unwrap()), "R2");
    let empty = Sample::new();
    assert_eq!(last_reference(&added(&empty, empty.component("R", "")).unwrap()), "R1");
    assert_eq!(last_reference(&added(&sparse, sparse.component("C", " ")).unwrap()), "C1");
    let two =
        [sparse.component("R", ""), sparse.component("R", "")].map(|component| CircuitEdit::AddComponent { component });
    let circuit = edited(&sparse, &two).unwrap();
    let references: Vec<_> = circuit.components.iter().map(|component| component.reference.as_str()).collect();
    assert_eq!(references, ["R1", "R3", "R2", "R4"]);
}

#[test]
fn a_taken_reference_is_refused_however_it_is_written() {
    let sample = Sample::new().with("R", &["R1"]);
    let error = added(&sample, sample.component("R", "r1")).unwrap_err();
    assert_eq!(error, DocError::ReferenceTaken { reference: "r1".into() });
}

#[test]
fn pins_are_set_one_by_one_and_only_those_of_the_symbol() {
    let sample = Sample::new().with("R", &["R1"]);
    let id = sample.circuit.components[0].id;
    let set = |number: &str, usage: Option<PinUse>| CircuitEdit::SetPins {
        component: id,
        pins: [(number.to_owned(), usage)].into(),
    };
    let sda = Some(PinUse::net("SDA".into()));
    let circuit = edited(&sample, &[set("1", sda.clone()), set("2", Some(PinUse::Unused)), set("1", None)]).unwrap();
    assert_eq!(circuit.components[0].pins, [("2".to_owned(), PinUse::Unused)].into());
    assert!(sample.circuit.components[0].pins.is_empty(), "the circuit from before is untouched");

    let missing = edited(&sample, &[set("1", sda.clone()), set("9", sda)]).unwrap_err();
    assert_eq!(missing, DocError::NotFound { what: "pin", id: "9".into() });
    let nameless = edited(&sample, &[set("1", Some(PinUse::net(" ".into())))]).unwrap_err();
    assert!(matches!(nameless, DocError::InvalidArgs { field, .. } if field == "edits[0].pins.1.net"));
}

#[test]
fn a_new_page_comes_last_and_can_be_used_at_once() {
    let sample = Sample::new();
    let page = Page::new(PageId::new(), "Page 2");
    let mut component = sample.component("R", "R1");
    component.units[0].page = page.id;
    let edits = [CircuitEdit::AddPage { page: page.clone() }, CircuitEdit::AddComponent { component }];
    let circuit = edited(&sample, &edits).unwrap();
    assert_eq!(circuit.pages.iter().map(|page| page.name.as_str()).collect::<Vec<_>>(), ["Page 1", "Page 2"]);
    assert_eq!(circuit.components[0].units[0].page, page.id);

    let refused = |page: Page, expected: &str| match edited(&sample, &[CircuitEdit::AddPage { page }]).unwrap_err() {
        DocError::InvalidArgs { field, .. } => assert_eq!(field, expected),
        other => panic!("{other}"),
    };
    refused(Page { id: sample.circuit.pages[0].id, ..page.clone() }, "edits[0].page.id");
    refused(Page { name: " ".into(), ..page }, "edits[0].page.name");
}

struct Bench {
    sample: Sample,
    board: Board,
}

impl Bench {
    fn new() -> Self {
        let sample = Sample::new().with("R", &["R1"]);
        let board = Board::new(BoardId::new(), "Main", Some(sample.circuit.id));
        Self { sample, board }
    }

    fn edited(&self, edits: &[BoardEdit]) -> Result<Board, DocError> {
        apply::edited_board(&self.board, Some(&self.sample.circuit), self.sample.catalog(), edits)
    }

    fn placement(&self, x: i64) -> Placement {
        Placement {
            component: self.sample.circuit.components[0].id,
            at: Point::um(x, 0),
            angle: Angle::ZERO,
            side: Side::Front,
            locked: false,
            reference_text: None,
            value_text: None,
        }
    }
}

#[test]
fn a_component_has_one_place_and_a_locked_one_stays_there() {
    let mut bench = Bench::new();
    let place = |placement: Placement| [BoardEdit::Place { placement }];
    bench.board = bench.edited(&place(bench.placement(1000))).unwrap();
    bench.board = bench.edited(&place(Placement { locked: true, ..bench.placement(2000) })).unwrap();
    assert_eq!(bench.board.placements.len(), 1);
    assert_eq!(bench.board.placements[0].at, Point::um(2000, 0));

    let refused = bench.edited(&place(bench.placement(3000))).unwrap_err();
    assert_eq!(refused, DocError::Locked { reference: "R1".into() });
    let unlocked = bench.edited(&place(bench.placement(2000))).unwrap();
    assert!(!unlocked.placements[0].locked);

    let stranger = Placement { component: ComponentId::new(), ..bench.placement(0) };
    assert!(matches!(bench.edited(&place(stranger)), Err(DocError::NotFound { what: "component", .. })));
}

#[test]
fn copper_is_added_together_or_not_at_all() {
    let bench = Bench::new();
    let track = |layer: CopperLayer, width: i64| Track {
        id: TrackId::new(),
        net: Some("SDA".into()),
        layer,
        width: Length::from_um(width),
        from: Point::um(0, 0),
        to: Point::um(5000, 0),
    };
    let add = |tracks: Vec<Track>| [BoardEdit::Lay { tracks, vias: Vec::new() }];
    let inner = CopperLayer::inner(1).unwrap();
    assert_eq!(bench.edited(&add(vec![track(CopperLayer::FRONT, 200); 1])).unwrap().tracks.len(), 1);

    let refused = |tracks: Vec<Track>, expected: &str| match bench.edited(&add(tracks)).unwrap_err() {
        DocError::InvalidArgs { field, .. } => assert_eq!(field, expected),
        other => panic!("{other}"),
    };
    refused(vec![track(CopperLayer::FRONT, 200), track(inner, 200)], "edits[0].tracks[1].layer");
    refused(vec![track(CopperLayer::BACK, 0)], "edits[0].tracks[0].width");
    refused(vec![track(CopperLayer::BACK, 200); 2], "edits[0].tracks[1].id");
}

#[test]
fn unchanged_parts_of_a_circuit_are_shared_with_the_one_before() {
    let sample = Sample::new().with("R", &["R1", "R2"]);
    let edit = CircuitEdit::SetPins {
        component: sample.circuit.components[1].id,
        pins: [("1".to_owned(), Some(PinUse::Unused))].into(),
    };
    let circuit = edited(&sample, &[edit]).unwrap();
    assert!(Arc::ptr_eq(&circuit.components[0], &sample.circuit.components[0]));
    assert!(!Arc::ptr_eq(&circuit.components[1], &sample.circuit.components[1]));
    assert!(Arc::ptr_eq(&circuit.pages[0], &sample.circuit.pages[0]));
}

#[test]
fn copper_goes_to_the_other_half_of_a_net_that_is_split() {
    let mut bench = Bench::new();
    bench.board = every_board_item(&Sample::new().with("R", &["R1", "R2", "R3"]));
    let class = NamedClass { name: "Supply".into(), class: NetClass::default(), nets: vec!["SDA".into()] };
    bench.board.rules.classes = vec![class];
    let (via, loose) = (bench.board.vias[0].id, &bench.board.loose[0]);
    let pad = LoosePad { footprint: loose.id, number: loose.pads.keys().next().unwrap().clone() };
    let areas = bench.board.areas.iter().filter(|area| area.kind.net().is_some()).map(|area| area.id).collect();
    let copper = CopperIds { vias: vec![via], areas, pads: vec![pad], ..CopperIds::default() };
    let split = |is_new, copper: &CopperIds| {
        let (net, into) = ("SDA".into(), "SDA_2".into());
        bench.edited(&[BoardEdit::SplitNet { net, into, is_new, copper: copper.clone() }])
    };
    let count = |board: &Board, name: &str| board.nets().filter(|net| net.as_str() == name).count();
    let before = count(&bench.board, "SDA");

    let board = split(false, &copper).unwrap();
    assert_eq!(["SDA", "SDA_2"].map(|name| count(&board, name)), [before - 3, 3], "via, area and pad");
    assert!(Arc::ptr_eq(&board.tracks[0], &bench.board.tracks[0]));
    let board = split(true, &copper).unwrap();
    assert_eq!(count(&board, "SDA_2"), 4, "and the net class");
    check::board(&board).unwrap();

    let unknown = CopperIds { tracks: vec![TrackId::new()], ..CopperIds::default() };
    assert!(matches!(split(true, &unknown), Err(DocError::NotFound { what: "track", .. })));
}

#[test]
fn nets_are_renamed_wherever_a_board_names_them() {
    let mut bench = Bench::new();
    bench.board = every_board_item(&Sample::new().with("R", &["R1", "R2", "R3"]));
    let class = |name: &str, nets: &[&str]| NamedClass {
        name: name.into(),
        class: NetClass::default(),
        nets: nets.iter().map(|net| NetName::new(net)).collect(),
    };
    let in_tracks = bench.board.tracks[0].net.clone().unwrap().to_string();
    bench.board.rules.classes = vec![class("Supply", &["VCC", &in_tracks]), class("Signal", &["SDA", "SCL"])];
    let rename = |names: &[(&str, &str)]| {
        let names = names.iter().map(|(old, new)| (NetName::new(old), NetName::new(new))).collect();
        bench.edited(&[BoardEdit::RenameNets { names }])
    };
    let count = |board: &Board, name: &str| board.nets().filter(|net| net.as_str() == name).count();
    let mentions = [&in_tracks, "SDA"].map(|name| count(&bench.board, name));
    assert_eq!(mentions, [3, 9], "tracks and class; via, area, drawings, pad and class");

    let renamed = rename(&[("SDA", "DATA")]).unwrap();
    assert_eq!([&in_tracks, "SDA", "DATA"].map(|name| count(&renamed, name)), [3, 0, 9]);
    assert!(renamed.tracks.iter().zip(&bench.board.tracks).all(|(after, before)| Arc::ptr_eq(after, before)));
    let swapped = rename(&[("SDA", &in_tracks), (&in_tracks, "SDA")]).unwrap();
    assert_eq!([&in_tracks, "SDA"].map(|name| count(&swapped, name)), [9, 3]);

    let merged = rename(&[(&in_tracks, "SDA")]).unwrap();
    let classes = merged.rules.classes.iter().map(|class| class.nets.len());
    assert_eq!(classes.collect::<Vec<_>>(), [2, 1], "a net has one class");
    check::board(&merged).unwrap();
    assert!(matches!(rename(&[("SDA", " ")]), Err(DocError::InvalidArgs { field, .. }) if field == "edits[0].names"));
}
