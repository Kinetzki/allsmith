use allsmith_electronics_model::{
    testing::{chip, header, track, via},
    *,
};
use gerber_parser::gerber_types::{
    ExtendedPosition::{self, Bottom as BottomCopper, Inner, Top as TopCopper},
    FileAttribute, FileFunction,
    FilePolarity::{self, Negative, Positive},
    Part,
    Position::{Bottom, Top},
    Profile,
};

use crate::bench::{Bench, footprint, long, mm, pad, polygon, rectangle, round, surface};

fn copper(layer: i32, pos: ExtendedPosition) -> FileFunction {
    FileFunction::Copper { layer, pos, copper_type: None }
}

/// The files that every board has beside its copper, with what they say about themselves.
fn others() -> [(&'static str, FileFunction, FilePolarity); 7] {
    [
        ("F_Mask", FileFunction::SolderMask { pos: Top, index: None }, Negative),
        ("F_Paste", FileFunction::Paste(Top), Positive),
        ("F_Silkscreen", FileFunction::Legend { pos: Top, index: None }, Positive),
        ("B_Mask", FileFunction::SolderMask { pos: Bottom, index: None }, Negative),
        ("B_Paste", FileFunction::Paste(Bottom), Positive),
        ("B_Silkscreen", FileFunction::Legend { pos: Bottom, index: None }, Positive),
        ("Edge_Cuts", FileFunction::Profile(Some(Profile::NonPlated)), Positive),
    ]
}

#[test]
fn t_fab_02_every_layer_has_a_file_that_says_what_it_is() {
    let two = vec![("F_Cu", copper(1, TopCopper), Positive), ("B_Cu", copper(2, BottomCopper), Positive)];
    let four = vec![
        ("F_Cu", copper(1, TopCopper), Positive),
        ("In1_Cu", copper(2, Inner), Positive),
        ("In2_Cu", copper(3, Inner), Positive),
        ("B_Cu", copper(4, BottomCopper), Positive),
    ];
    for (count, copper) in [(2, two), (4, four)] {
        let package = Bench::new(count).package();
        let expected: Vec<_> = copper.into_iter().chain(others()).collect();
        let lists = ["PTH.drl", "NPTH.drl", "job.gbrjob", "positions.csv", "bom.csv"].map(str::to_owned);
        let names = expected.iter().map(|(name, ..)| format!("{name}.gbr")).chain(lists);
        assert_eq!(package.names, names.map(|name| format!("Main-{name}")).collect::<Vec<_>>());
        for (name, function, polarity) in expected {
            let picture = package.layer(name);
            assert_eq!((picture.shows(), picture.polarity()), (&function, polarity), "{name}");
            assert!(picture.file_attributes.contains(&FileAttribute::Part(Part::Single)));
            assert!(picture.file_attributes.contains(&FileAttribute::SameCoordinates(None)));
        }
    }
}

#[test]
fn t_fab_02_inner_layers_show_plated_pads_vias_and_their_own_tracks() {
    let mut bench = Bench::new(4);
    bench.place("R1", chip("R_0603"), 10.0, 15.0);
    bench.place("J1", header("Pins_1x02"), 20.0, 15.0).nets = vec![Some("SDA".into()), None];
    bench.board.vias = vec![via("SDA", mm(5.0, 5.0))];
    let layer = CopperLayer::inner(2).unwrap();
    bench.board.tracks = track("SDA", layer, &[mm(5.0, 5.0), mm(20.0, 16.27)]);
    let package = bench.package();
    let pads = [
        "ComponentPad: rectangle 1.7x1.7 at 20,16.27; net SDA; of J1",
        "ComponentPad: circle 1.7 at 20,13.73; not connected; of J1",
        "ViaPad: circle 0.6 at 5,5; net SDA",
    ];
    assert_eq!(package.layer("In1_Cu").described(), pads);
    let track = "Conductor: line 0.2 from 5,5 to 20,16.27; net SDA";
    assert_eq!(package.layer("In2_Cu").described(), [&pads[..], &[track]].concat());
}

#[test]
fn t_fab_07_a_via_has_no_pad_where_it_has_no_ring() {
    let mut bench = Bench::new(4);
    bench.board.vias = vec![via("SDA", mm(5.0, 5.0)), via("SDA", mm(10.0, 5.0))];
    let everywhere = bench.package();
    let inner = CopperLayer::inner(1).map(Layer::Copper).into_iter().collect();
    bench.bare_vias = [(bench.board.vias[0].id, inner)].into();
    let package = bench.package();
    let pads = ["ViaPad: circle 0.6 at 5,5; net SDA", "ViaPad: circle 0.6 at 10,5; net SDA"];
    for (layer, expected) in [("F_Cu", &pads[..]), ("In1_Cu", &pads[1..]), ("In2_Cu", &pads), ("B_Cu", &pads)] {
        assert_eq!(package.layer(layer).described(), expected, "{layer}");
    }
    assert_eq!(package.drilled("PTH"), everywhere.drilled("PTH"), "both are drilled");
}

/// Parts, contacts of plugs and copper that is drawn by hand are not the same to a manufacturer.
#[test]
fn t_fab_02_copper_says_what_it_is_for() {
    let contact = pad(PadKind::Contact, rectangle(1.0, 2.0), &["*.Cu"]);
    let without_number = Pad { number: String::new(), at: mm(3.0, 0.0), ..surface(round(1.0)) };
    let line = Shape::Lines { points: vec![mm(0.0, 3.0), mm(1.0, 3.0)] };
    let layer = Layer::Copper(CopperLayer::FRONT);
    let place = TextPlace { at: mm(0.0, 5.0), angle: Angle::ZERO, style: TextStyle::BOARD, hidden: false };
    let own = Footprint {
        drawings: vec![LayerDrawing { layer, shape: line, width: long(0.2), filled: false }],
        texts: vec![LayerText { layer, text: "I".into(), place }],
        ..footprint(vec![contact, without_number])
    };
    let mut bench = Bench::new(4);
    bench.place("J1", own, 10.0, 10.0);
    let package = bench.package();
    let front = package.layer("F_Cu").described();
    let expected = [
        "ConnectorPad: rectangle 1x2 at 10,10; not connected; pin J1.1; of J1",
        "SmdPad(CopperDefined): circle 1 at 13,10; no net; pin J1.; of J1",
        "EtchedComponent: line 0.2 from 10,13 to 11,13; no net; of J1",
    ];
    assert_eq!(front[..3], expected);
    let [written] = &front[3..] else { panic!("the letter is one line: {front:?}") };
    assert!(written.starts_with("NonConductor: line 0.15 from ") && written.ends_with("; no net; of J1"), "{written}");
    assert_eq!(package.layer("In1_Cu").described(), ["Conductor: rectangle 1x2 at 10,10; not connected; of J1"]);
    assert_eq!(package.layer("B_Cu").described(), [expected[0]]);
}

#[test]
fn t_fab_02_drawings_and_texts_belong_to_their_layers() {
    let mut bench = Bench::new(2);
    bench.draw("F.SilkS", Shape::Lines { points: vec![mm(1.0, 1.0), mm(2.0, 1.0), mm(2.0, 3.0)] }, 0.12, false);
    bench.draw("B.Mask", polygon(&[[1.0, 1.0], [3.0, 1.0], [1.0, 3.0]]), 0.0, true);
    bench.draw("F.Paste", Shape::Circle { center: mm(5.0, 5.0), radius: long(0.5) }, 0.0, true);
    bench.draw("B.Cu", Shape::Lines { points: vec![mm(1.0, 1.0), mm(2.0, 1.0)] }, 0.12, false);
    bench.draw("Dwgs.User", Shape::Lines { points: vec![mm(1.0, 1.0), mm(2.0, 1.0)] }, 0.12, false);
    let package = bench.package();
    let cases = [
        ("F_Cu", vec![]),
        ("B_Cu", vec!["NonConductor: line 0.12 from 1,1 to 2,1; no net"]),
        ("F_Mask", vec![]),
        ("F_Paste", vec!["Material: line 1 from 5,5 to 5,5"]),
        ("F_Silkscreen", vec!["Material: line 0.12 from 1,1 to 2,1", "Material: line 0.12 from 2,1 to 2,3"]),
        ("B_Mask", vec!["Material: region with 3 corners"]),
        ("B_Paste", vec![]),
        ("B_Silkscreen", vec![]),
    ];
    for (layer, expected) in cases {
        assert_eq!(package.layer(layer).described(), expected, "{layer}");
    }
}

/// As KiCad does it: only the lists for the assembly leave such parts out.
#[test]
fn t_fab_02_a_component_that_is_not_fitted_keeps_its_pads_and_print() {
    let layers = ["F_Cu", "F_Mask", "F_Paste", "F_Silkscreen"];
    let described = |is_fitted| {
        let mut bench = Bench::new(2);
        bench.place("R1", chip("R_0603"), 10.0, 15.0).is_fitted = is_fitted;
        let package = bench.package();
        layers.map(|layer| package.layer(layer).described())
    };
    let fitted = described(true);
    assert!(fitted.iter().all(|objects| !objects.is_empty()));
    assert_eq!(described(false), fitted);
}

/// The letters of a reference stand where the footprint has them, on the side where the part is.
#[test]
fn t_fab_02_references_are_printed_on_the_side_of_the_component() {
    for (side, printed, empty) in
        [(Side::Front, "F_Silkscreen", "B_Silkscreen"), (Side::Back, "B_Silkscreen", "F_Silkscreen")]
    {
        let mut bench = Bench::new(2);
        let placed = bench.place("I", chip("R_0603"), 10.0, 15.0);
        placed.side = side;
        let package = bench.package();
        assert_eq!(package.layer(empty).described(), [""; 0]);
        let picture = package.layer(printed);
        assert!(picture.objects.iter().all(|object| object.component.as_deref() == Some("I") && object.net.is_none()));
        // The stroke of an "I" is upright in the middle, 1.43 mm above the part, which is below it on the back.
        let y = if side == Side::Front { 16.43 } else { 13.57 };
        assert!(picture.is_dark(10.0, y));
        assert!(!picture.is_dark(10.3, y) && !picture.is_dark(10.0, 30.0 - y));
    }
}
