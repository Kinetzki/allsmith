//! T-ELEC-12: the reference and the value of a component are moved on their own, and still belong to it.

use allsmith_electronics_model::*;

const TURNS: [Turn; 4] = [Turn::None, Turn::Quarter, Turn::Half, Turn::ThreeQuarters];

/// Above the component as in most footprints, moved before, and on its head.
fn own_places() -> [TextPlace; 3] {
    let style = TextStyle { horizontal: Horizontal::Left, vertical: Vertical::Bottom, ..TextStyle::BOARD };
    let place = |at, angle| TextPlace { at, angle: Angle::from_degrees(angle), style, hidden: false };
    [place(Point::um(0, 1_430), 0), place(Point::um(-2_317, 645), 45), place(Point::um(900, -1_430), 180)]
}

fn components() -> impl Iterator<Item = Placement> {
    let stands = [0, 30, 90, 270].into_iter().flat_map(|angle| [Side::Front, Side::Back].map(|side| (angle, side)));
    stands.map(|(angle, side)| Placement {
        component: ComponentId::new(),
        at: Point::um(31_300, 4_200),
        angle: Angle::from_degrees(angle),
        side,
        locked: false,
        reference_text: None,
        value_text: None,
    })
}

fn motions(flipped: bool) -> [Motion; 3] {
    [(0, [5_000, -1_250]), (90, [0, 0]), (217, [-300, 40])].map(|(turn, [x, y])| Motion {
        around: Point::um(30_000, 5_000),
        turn: Angle::from_degrees(turn),
        flipped,
        by: Point::um(x, y),
    })
}

fn shown(own: TextPlace, component: &Placement) -> TextPlace {
    own.on_board(&component.frame(), component.angle)
}

fn assert_stands(text: TextPlace, at: Point, angle: Angle, what: &str) {
    assert!(text.at.distance(at) <= 3.0, "{what}: {:?} instead of {at:?}", text.at);
    assert_eq!(text.angle, angle, "{what}");
}

#[test]
fn t_elec_12_a_text_stands_where_it_was_put_and_then_goes_along_with_its_component() {
    for component in components() {
        for own in own_places() {
            for motion in motions(false) {
                let what = format!("{own:?} of {component:?}, {motion:?}");
                let before = shown(own, &component);
                let moved = motion.caption(own, &component.frame(), component.angle);
                let put = shown(moved, &component);
                assert_stands(put, motion.point(before.at), before.angle + motion.turn, &what);
                assert_eq!((moved.style, moved.hidden), (own.style, own.hidden), "{what}");
                for further in motions(false) {
                    let along = shown(moved, &further.placement(&component));
                    assert_stands(along, further.point(put.at), put.angle + further.turn, &what);
                }
                for flip in motions(true) {
                    // As with any text on a board: on the other side it reads as in a mirror.
                    let along = shown(moved, &flip.placement(&component));
                    assert_stands(along, flip.point(put.at), -(put.angle + flip.turn), &what);
                }
            }
        }
    }
}

#[test]
fn t_elec_12_a_text_on_a_page_is_found_again_from_where_it_stands() {
    for (turn, mirrored) in TURNS.iter().flat_map(|turn| [false, true].map(|mirrored| (*turn, mirrored))) {
        let symbol = Frame::on_page(Point::um(50_800, 25_400), turn, mirrored);
        for own in own_places() {
            assert_eq!(own.on_page(&symbol, turn).off_page(&symbol, turn), own, "{turn:?}, mirrored: {mirrored}");
        }
    }
}

#[test]
fn a_point_is_found_again_from_where_it_is_seen() {
    let own = Point::nm(1_234_567, -7_654_321);
    for angle in [0, 45, 90, 137, 270].map(Angle::from_degrees) {
        for side in [Side::Front, Side::Back] {
            let frame = Frame::on_board(Point::um(-12_000, 7_001), angle, side);
            assert!(frame.own_point(frame.point(own)).distance(own) <= 2.0, "{angle:?} on the {side:?}");
        }
    }
}

#[test]
fn a_text_that_would_stand_on_its_head_covers_the_same_area_upright() {
    for place in own_places() {
        for angle in [0, 45, 90, 91, 180, 270, 271, 300].map(Angle::from_degrees) {
            let turned = TextPlace { angle, ..place };
            let upright = turned.upright();
            assert!(!upright.angle.is_on_its_head());
            let [a, b] = [turned, upright].map(|place| Bounds::around(&place.patches("HH")).unwrap());
            // The pen runs a little beyond the letters, and not to the same amount at every edge.
            let slack = place.style.size.height.nm() as f64;
            assert!(a.min.distance(b.min) < slack && a.max.distance(b.max) < slack, "{angle:?}: {a:?}, {b:?}");
        }
    }
}
