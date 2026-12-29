use std::{collections::HashMap, io::Cursor, sync::Arc};

use allsmith_electronics_model::{
    testing::{Sample, chip, every_board_item, every_circuit_item, header, track, via},
    *,
};
use allsmith_electronics_state::{BoardState, CircuitState, FootprintOwner, Netlist, Outline, PlacedFootprint};
use allsmith_fabrication_writer::{FabricationError, package};
use zip::ZipArchive;

use crate::{
    bench::{Bench, mm},
    reader::Package,
};

/// A resistor and two pins, joined by a track on each side and a via between them.
fn simple_board() -> Bench {
    let mut bench = Bench::new(2);
    bench.place("R1", chip("R_0603"), 10.0, 15.0).nets = vec![Some("VCC".into()), Some("SDA".into())];
    bench.place("J1", header("Pins_1x02"), 20.0, 15.0).nets = vec![Some("SDA".into()), None];
    bench.board.tracks = track("SDA", CopperLayer::FRONT, &[mm(10.825, 15.0), mm(14.0, 20.0)]);
    bench.board.tracks.extend(track("SDA", CopperLayer::BACK, &[mm(14.0, 20.0), mm(20.0, 16.27)]));
    bench.board.vias = vec![via("SDA", mm(14.0, 20.0))];
    bench
}

#[test]
fn t_fab_01_the_package_holds_every_file_of_a_two_layer_board() {
    let names = [
        "Main-F_Cu.gbr",
        "Main-B_Cu.gbr",
        "Main-F_Mask.gbr",
        "Main-F_Paste.gbr",
        "Main-F_Silkscreen.gbr",
        "Main-B_Mask.gbr",
        "Main-B_Paste.gbr",
        "Main-B_Silkscreen.gbr",
        "Main-Edge_Cuts.gbr",
        "Main-PTH.drl",
        "Main-NPTH.drl",
        "Main-job.gbrjob",
        "Main-positions.csv",
        "Main-bom.csv",
    ];
    assert_eq!(simple_board().package().names, names);
}

#[test]
fn t_fab_01_pads_tracks_and_vias_are_in_their_places_on_both_copper_layers() {
    let package = simple_board().package();
    assert_eq!(
        package.layer("F_Cu").described(),
        [
            "SmdPad(CopperDefined): shape at 9.175,15; net VCC; pin R1.1; of R1",
            "SmdPad(CopperDefined): shape at 10.825,15; net SDA; pin R1.2; of R1",
            "ComponentPad: rectangle 1.7x1.7 at 20,16.27; net SDA; pin J1.1; of J1",
            "ComponentPad: circle 1.7 at 20,13.73; not connected; pin J1.2; of J1",
            "ViaPad: circle 0.6 at 14,20; net SDA",
            "Conductor: line 0.2 from 10.825,15 to 14,20; net SDA",
        ]
    );
    assert_eq!(
        package.layer("B_Cu").described(),
        [
            "ComponentPad: rectangle 1.7x1.7 at 20,16.27; net SDA; pin J1.1; of J1",
            "ComponentPad: circle 1.7 at 20,13.73; not connected; pin J1.2; of J1",
            "ViaPad: circle 0.6 at 14,20; net SDA",
            "Conductor: line 0.2 from 14,20 to 20,16.27; net SDA",
        ]
    );
}

#[test]
fn t_fab_01_the_outline_and_its_cutouts_are_closed_lines() {
    let mut bench = Bench::new(2);
    let cutout = vec![mm(10.0, 10.0), mm(12.5, 10.0), mm(10.0, 12.000_001)];
    if let Outline::Closed { cutouts, .. } = &mut bench.outline {
        cutouts.push(cutout);
    }
    assert_eq!(
        bench.package().layer("Edge_Cuts").described(),
        [
            "Profile: line 0.05 from 0,0 to 50,0",
            "Profile: line 0.05 from 50,0 to 50,30",
            "Profile: line 0.05 from 50,30 to 0,30",
            "Profile: line 0.05 from 0,30 to 0,0",
            "Profile: line 0.05 from 10,10 to 12.5,10",
            "Profile: line 0.05 from 12.5,10 to 10,12.000001",
            "Profile: line 0.05 from 10,12.000001 to 10,10",
        ]
    );
}

#[test]
fn t_fab_01_holes_are_drilled_where_the_pads_and_the_via_are() {
    let package = simple_board().package();
    let head = ["M48", "FMAT,2", "METRIC"];
    let plated =
        ["T1C0.300", "T2C1.000", "%", "G90", "G05", "T1", "X14.0Y20.0", "T2", "X20.0Y13.73", "X20.0Y16.27", "M30"];
    assert_eq!(package.drilled("PTH"), [&head[..], &plated].concat());
    assert_eq!(package.drilled("NPTH"), [&head[..], &["%", "G90", "G05", "M30"]].concat());
}

#[test]
fn t_fab_01_the_same_board_gives_the_same_bytes_without_a_date() {
    let state = simple_board().state();
    let bytes = package(&state, None).unwrap();
    assert_eq!(bytes, package(&state, None).unwrap());
    let mut archive = ZipArchive::new(Cursor::new(&bytes)).unwrap();
    for index in 0..archive.len() {
        let modified = archive.by_index(index).unwrap().last_modified().unwrap();
        assert_eq!((modified.year(), modified.month(), modified.day()), (1980, 1, 1));
    }
}

#[test]
fn t_fab_01_a_board_without_an_outline_is_refused() {
    let mut bench = simple_board();
    bench.outline = Outline::Missing { reason: "the edge is open at 3, 4".into() };
    let error = package(&bench.state(), None).unwrap_err();
    assert_eq!(error, FabricationError::NoOutline { reason: "the edge is open at 3, 4".into() });
}

#[test]
fn t_fab_01_a_component_without_a_place_is_in_no_file_of_the_board() {
    let mut bench = Bench::new(2);
    let waiting = bench.place("R1", chip("R_0603"), 10.0, 15.0);
    waiting.is_placed = false;
    let package = bench.package();
    for layer in ["F_Cu", "F_Mask", "F_Paste", "F_Silkscreen"] {
        assert_eq!(package.layer(layer).described(), [""; 0], "{layer}");
    }
    assert_eq!(package.rows("positions").len(), 1);
}

/// Everything at once must give files that can be read.
#[test]
fn t_fab_01_every_kind_of_item_can_be_packed() {
    let sample = every_circuit_item();
    let board = every_board_item(&sample);
    let state = state_of(&sample, board);
    let circuit = CircuitState {
        circuit: Arc::new(sample.circuit.clone()),
        symbols: Default::default(),
        footprints: None,
        simulation_models: Default::default(),
        netlist: Netlist::default(),
        problems: Vec::new(),
    };
    let package = Package::open(&package(&state, Some(&circuit)).unwrap());
    for name in package.names.iter().filter_map(|name| name.strip_prefix("Main-")?.strip_suffix(".gbr")) {
        package.layer(name);
    }
    assert_eq!(package.names.len(), 16);
}

/// What the builder makes of a board, as far as the package needs it.
fn state_of(sample: &Sample, board: Board) -> BoardState {
    let footprints: HashMap<_, _> = sample.footprints.iter().map(|footprint| (footprint.id, footprint)).collect();
    let components = sample.circuit.components.iter().filter_map(|component| {
        let footprint = footprints[&component.footprint?];
        let placement = board.placement(component.id);
        Some(PlacedFootprint {
            owner: FootprintOwner::Component(component.id),
            reference: component.reference.clone(),
            value: component.value.clone(),
            footprint: Arc::clone(footprint),
            at: placement.map_or(Point::ORIGIN, |placement| placement.at),
            angle: placement.map_or(Angle::ZERO, |placement| placement.angle),
            side: placement.map_or(Side::Front, |placement| placement.side),
            is_placed: placement.is_some(),
            is_locked: false,
            is_fitted: component.fitted,
            presence: component.presence,
            reference_place: placement.and_then(|placement| placement.reference_text),
            value_place: placement.and_then(|placement| placement.value_text),
            nets: vec![None; footprint.pads.len()],
            copper_layers: board.copper_layers,
        })
    });
    let loose = board.loose.iter().map(|loose| PlacedFootprint {
        owner: FootprintOwner::Loose(loose.id),
        reference: loose.reference.clone(),
        value: loose.value.clone(),
        footprint: Arc::clone(footprints[&loose.footprint]),
        at: loose.at,
        angle: loose.angle,
        side: loose.side,
        is_placed: true,
        is_locked: false,
        is_fitted: loose.fitted,
        presence: loose.presence,
        reference_place: loose.reference_text,
        value_place: loose.value_text,
        nets: vec![Some("SDA".into()), None],
        copper_layers: board.copper_layers,
    });
    let placed = components.chain(loose).map(Arc::new).collect();
    let edge = vec![mm(0.0, 0.0), mm(60.0, 0.0), mm(60.0, 60.0), mm(0.0, 60.0)];
    BoardState {
        outline: Outline::Closed { edge, cutouts: Vec::new() },
        footprints: placed,
        open_connections: Vec::new(),
        areas: Vec::new(),
        bare_vias: Default::default(),
        problems: Vec::new(),
        is_settled: true,
        board: Arc::new(board),
    }
}
