//! An outline that crosses itself everywhere would keep the filling of areas and the factory files busy for minutes.

use std::f64::consts::TAU;

use allsmith_doc_checks::DocError;
use allsmith_electronics_model::*;

fn on_circle(part: f64) -> Point {
    let (sin, cos) = (part * TAU).sin_cos();
    Point::nm((1e8 * cos).round() as i64, (1e8 * sin).round() as i64)
}

/// Goes from each corner to the one almost opposite. Every side crosses all others but its neighbours.
fn star(corners: usize) -> Vec<Point> {
    assert!(corners % 2 == 1);
    (0..corners).map(|index| on_circle((index * (corners / 2) % corners) as f64 / corners as f64)).collect()
}

/// Teeth side by side that never touch.
fn comb(teeth: i64, slope: i64) -> Vec<Point> {
    let tooth = |index: i64| {
        let corner = |place: i64, height: i64| Point::um(place * 4 + height * slope, height * 1_000);
        [corner(4 * index, 0), corner(4 * index, 400), corner(4 * index + 1, 400), corner(4 * index + 1, 0)]
    };
    let back = [Point::um(16 * teeth, -1_000), Point::um(0, -1_000)];
    (0..teeth).flat_map(tooth).chain(back).collect()
}

fn refused(outline: Vec<Point>) -> bool {
    let layers = [Layer::Copper(CopperLayer::FRONT)].into_iter().collect();
    let kind = AreaKind::Copper { net: None, priority: 0, fill: AreaFill::default() };
    let area = Area { id: AreaId::new(), name: String::new(), layers, outline, cutouts: Vec::new(), kind };
    match check::area(&area) {
        Ok(()) => false,
        Err(DocError::InvalidArgs { field, reason }) => {
            assert_eq!(field, "outline", "{reason}");
            true
        }
        Err(other) => panic!("{other}"),
    }
}

#[test]
fn t_elec_03_an_outline_may_cross_itself_a_few_times() {
    // 41 * 38 / 2 = 779 crossings and 101 * 98 / 2 = 4,949.
    assert!(!refused(star(41)));
    assert!(refused(star(101)));
    let shape = Shape::Polygon { points: star(101) };
    let drawing = LayerDrawing { layer: Layer::Print(Side::Front), shape, width: Length::ZERO, filled: true };
    let drawing = BoardDrawing { id: MarkId::new(), drawing, net: None };
    let Err(DocError::InvalidArgs { field, .. }) = check::board_drawing(&drawing) else { panic!("it has a surface") };
    assert_eq!(field, "drawing.shape.points");
}

#[test]
fn t_elec_03_a_filled_line_with_open_ends_may_cross_itself_no_more_often() {
    let width = Length::from_um(100);
    let lines = |corners: usize| Shape::Lines { points: star(corners) };
    let on_board = |corners: usize, filled: bool| {
        let drawing = LayerDrawing { layer: Layer::Print(Side::Front), shape: lines(corners), width, filled };
        check::board_drawing(&BoardDrawing { id: MarkId::new(), drawing, net: None })
    };
    assert_eq!((on_board(41, true), on_board(101, false)), (Ok(()), Ok(())));
    let Err(DocError::InvalidArgs { field, .. }) = on_board(101, true) else { panic!("it has an inside") };
    assert_eq!(field, "drawing.shape.points");

    let with_pad = |filled: bool| {
        let mut footprint = testing::chip("Pad");
        let drawings = vec![PadDrawing { shape: lines(101), width, filled }];
        footprint.pads[0].shape = PadShape::Custom { base: PadBase::Circle, size: Size::square(width), drawings };
        check::footprint(&footprint)
    };
    assert_eq!(with_pad(false), Ok(()));
    let Err(DocError::InvalidArgs { field, .. }) = with_pad(true) else { panic!("it has an inside") };
    assert_eq!(field, "pads[0].shape.drawings[0].shape.points");
}

#[test]
fn t_elec_03_an_outline_with_very_many_corners_is_fine_as_long_as_they_are_in_order() {
    let round: Vec<Point> = (0..limits::MAX_CORNERS).map(|index| on_circle(index as f64 / 1e5)).collect();
    assert!(!refused(round));
    assert!(!refused(comb(20_000, 0)));
    assert!(!refused(comb(500, 1_000)), "also when every tooth lies beside many others");
}

#[test]
fn t_elec_03_a_way_to_a_hole_and_back_crosses_nothing() {
    let corners =
        [[0, 0], [100, 0], [100, 100], [0, 100], [0, 50], [40, 50], [40, 60], [60, 60], [60, 50], [40, 50], [0, 50]];
    assert!(!refused(corners.map(|[x, y]| Point::um(1_000 * x, 1_000 * y)).to_vec()));
}

#[test]
fn t_elec_03_even_the_worst_outline_is_refused_soon() {
    let ends = |index: usize| on_circle((index % 2) as f64 / 2.0 + (index / 2) as f64 / 4e5);
    assert!(refused((0..limits::MAX_CORNERS).map(ends).collect()));
    assert!(refused(comb(20_000, 1_000)), "nothing crosses here, but every side lies beside all others");
}
