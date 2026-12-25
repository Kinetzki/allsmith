use std::{collections::BTreeMap, sync::Arc};

use allsmith_board_sync::follow;
use allsmith_electronics_model::{Angle, Point, Side, apply, testing::Sample};

#[test]
fn t_sync_04_a_component_stays_in_its_place_when_it_gets_another_footprint() {
    let sample = Sample::new().with("R", &["R1", "R2"]).connect("OUT", &[("R1", "1"), ("R2", "1")]);
    let mut board = sample.board();
    let placement = Arc::make_mut(&mut board.placements[0]);
    placement.at = Point::um(12_345, 6_789);
    placement.angle = Angle::from_degrees(35);
    placement.side = Side::Back;
    placement.locked = true;
    let placements = board.placements.clone();

    let mut circuit = sample.circuit.clone();
    Arc::make_mut(&mut circuit.components[0]).footprint = Some(sample.footprint("Pins_1x02").id);
    let symbols: BTreeMap<_, _> = sample.symbols.iter().map(|symbol| (symbol.id, Arc::clone(symbol))).collect();
    let [before, after] = [&sample.circuit, &circuit].map(|circuit| allsmith_netlister::nets(circuit, &symbols));
    let edits = follow(&board, &before, &after);
    let board = apply::edited_board(&board, Some(&circuit), sample.catalog(), &edits).unwrap();
    assert_eq!(board.placements, placements);
}
