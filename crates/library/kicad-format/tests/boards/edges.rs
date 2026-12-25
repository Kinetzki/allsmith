//! T-KICAD-13: the edge of a board, and where our origin lies on KiCad's sheet (A188).

use allsmith_electronics_model::{BoardOutline, Point};
use allsmith_electronics_state::Outline;

use super::support::{mm, read, read_file};

fn line(from: &str, to: &str) -> String {
    format!("(gr_line (start {from}) (end {to}) (stroke (width 0.1)) (layer \"Edge.Cuts\"))")
}

fn sorted(mut points: Vec<Point>) -> Vec<Point> {
    points.sort_by_key(|point| (point.x, point.y));
    points
}

#[test]
fn t_kicad_13_ends_that_nearly_meet_close_the_edge() {
    let edge = line("100 100", "120 100.0035")
        + &line("120.0035 100", "120 90")
        + &line("120 90", "100.002 90.002")
        + &line("100 90", "100 100");
    let state = read(&edge).state();
    let Outline::Closed { edge, cutouts } = &state.outline else { panic!("{:?}", state.outline) };
    assert!(edge.len() >= 4 && cutouts.is_empty(), "{edge:?}");
}

#[test]
fn t_kicad_13_the_edge_can_be_part_of_a_footprint() {
    let piece = |from: &str, to: &str| {
        format!("(fp_line (start {from}) (end {to}) (stroke (width 0.1)) (layer \"Edge.Cuts\"))")
    };
    // Turned by 90 degrees, the notch goes from 120, 98 around 118, 96 to 120, 94.
    let notch = piece("2 0", "0 -2") + &piece("0 -2", "-2 0");
    let edge = line("100 100", "120 100")
        + &line("120 100", "120 98")
        + &line("120 94", "120 90")
        + &line("120 90", "100 90")
        + &line("100 90", "100 100")
        + &format!("(footprint \"Notch\" (layer \"F.Cu\") (at 120 96 90) {notch})");
    let state = read(&edge).state();
    let Outline::Closed { edge, cutouts } = &state.outline else { panic!("{:?}", state.outline) };
    let expected = [(0.0, 0.0), (0.0, 10.0), (18.0, 4.0), (20.0, 0.0), (20.0, 2.0), (20.0, 6.0), (20.0, 10.0)];
    assert_eq!(sorted(edge.clone()), expected.map(|(x, y)| mm(x, y)));
    assert_eq!(cutouts.len(), 0);
}

#[test]
fn t_kicad_13_other_closed_shapes_are_cut_out() {
    let read = read(
        "(gr_rect (start 100 100) (end 120 90) (stroke (width 0.1)) (fill no) (layer \"Edge.Cuts\"))
        (gr_circle (center 105 95) (end 107 95) (stroke (width 0.1)) (fill no) (layer \"Edge.Cuts\"))
        (gr_poly (pts (xy 110 92) (xy 115 92) (xy 115 97)) (stroke (width 0.1)) (fill yes) (layer \"Edge.Cuts\"))",
    );
    let BoardOutline::Own { shapes } = &read.board.outline else { panic!("the board has an edge") };
    assert_eq!((shapes.len(), read.board.drawings.len(), read.left_out.len()), (3, 0, 0));
    let state = read.state();
    let Outline::Closed { edge, cutouts } = &state.outline else { panic!("{:?}", state.outline) };
    assert_eq!(sorted(edge.clone()), [(0.0, 0.0), (0.0, 10.0), (20.0, 0.0), (20.0, 10.0)].map(|(x, y)| mm(x, y)));
    assert_eq!(cutouts.len(), 2);
    let triangle = cutouts.iter().find(|cutout| cutout.len() == 3).unwrap();
    assert_eq!(sorted(triangle.clone()), [(10.0, 8.0), (15.0, 3.0), (15.0, 8.0)].map(|(x, y)| mm(x, y)));
}

#[test]
fn the_origin_is_the_one_of_kicad_or_the_lower_left_corner() {
    let edge = line("30 40", "50 40") + &line("50 40", "50 20") + &line("50 20", "30 40");
    let part = "(footprint \"F\" (at 25 60) (pad \"1\" smd rect (at 1 2) (size 1 1) (layers \"F.Cu\")))";
    let in_footprint =
        "(footprint \"F\" (at 25 60) (fp_rect (start 0 0) (end 9 -9) (width 0.1) (layer \"Edge.Cuts\")))";
    // Always the place of the via at 32, 35.
    let cases = [
        ("(setup (aux_axis_origin 10 20))".to_owned() + &edge, (22.0, -15.0)),
        (format!("(setup (aux_axis_origin 0 0)) {edge} {part}"), (2.0, 5.0)),
        (edge.clone(), (2.0, 5.0)),
        (format!("{edge} {in_footprint}"), (7.0, 25.0)),
        // Without an edge, everything else counts: here the middle of the pad at 26, 62 and the footprint's own place.
        (part.to_owned(), (7.0, 27.0)),
        (String::new(), (0.0, 0.0)),
    ];
    for (contents, (x, y)) in cases {
        let read = read_file(&format!(
            "(kicad_pcb (version 20260206) (layers (0 \"F.Cu\" signal) (2 \"B.Cu\" signal)) {contents}
            (via (at 32 35) (size 0.6) (drill 0.3) (layers \"F.Cu\" \"B.Cu\") (net \"\")))"
        ));
        assert_eq!(read.unwrap().board.vias[0].at, mm(x, y), "{contents}");
    }
}

#[test]
fn a_board_can_lie_anywhere_on_its_sheet() {
    let edge = line("1500 1600", "1520 1600") + &line("1520 1600", "1520 1590") + &line("1520 1590", "1500 1600");
    let board = format!("(kicad_pcb (version 20260206) (layers (0 \"F.Cu\" signal) (2 \"B.Cu\" signal)) {edge})");
    let read = read_file(&board).unwrap();
    assert_eq!(read.left_out, []);
    let state = read.state();
    let Outline::Closed { edge, .. } = &state.outline else { panic!("{:?}", state.outline) };
    assert_eq!(sorted(edge.clone()), [mm(0.0, 0.0), mm(20.0, 0.0), mm(20.0, 10.0)]);
}
