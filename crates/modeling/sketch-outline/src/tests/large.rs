use std::{f64::consts::TAU, time::Instant};

use allsmith_doc_model::Sketch;

use super::Drawing;
use crate::{Loop, Region, SketchError, outline};

const PIECES: u32 = 2000;

/// A round board of 200 mm with a wavy edge of lines and arcs, and 500 holes. The last hole has a place of its own.
fn board(last_hole: [f64; 2]) -> Sketch {
    let corner = |index: u32| {
        let angle = TAU * f64::from(index % PIECES) / f64::from(PIECES);
        [100.0 * angle.cos(), 100.0 * angle.sin()]
    };
    let mut draw = Drawing::default();
    for index in 0..PIECES {
        let (from, to) = (corner(index), corner(index + 1));
        if index % 2 == 0 {
            draw.line(from, to);
            continue;
        }
        // Bulges outwards with a radius of 0.2 mm. The centre lies on the inner side of the chord.
        let middle = [from[0].midpoint(to[0]), from[1].midpoint(to[1])];
        let half = (to[0] - from[0]).hypot(to[1] - from[1]) / 2.0;
        let inwards = (0.04 - half * half).sqrt() / middle[0].hypot(middle[1]);
        draw.arc(middle.map(|part| part * (1.0 - inwards)), from, to);
    }
    for index in 0..499_u32 {
        draw.circle([f64::from(index % 25) * 5.0 - 60.0, f64::from(index / 25) * 5.0 - 47.5], 2.0);
    }
    draw.circle(last_hole, 2.0);
    draw.done()
}

#[test]
fn a_large_board_is_checked_quickly() {
    let sketch = board([60.0, 47.5]);
    let started = Instant::now();
    let region = outline(&sketch).unwrap();
    let whole = started.elapsed();
    assert_eq!((region.edge.curves.len(), region.cutouts.len()), (PIECES as usize, 500));

    let loops: Vec<&Loop> = region.loops().collect();
    let started = Instant::now();
    assert!(loops.iter().all(|line| line.crosses_itself().is_none()));
    let is_free =
        |(index, line): (usize, &&Loop)| loops[index + 1..].iter().all(|other| line.crossing(other).is_none());
    assert!(loops.iter().enumerate().all(is_free));
    let pairs = started.elapsed();
    let started = Instant::now();
    let (cut, left_out) = Region::new(&region.edge, &[]).cut(&region.cutouts);
    let cutting = started.elapsed();
    assert_eq!((&cut, left_out.len()), (&region, 0));
    eprintln!("outline: {whole:?}, every loop with every other: {pairs:?}, cutting: {cutting:?}");
    // Optimised, all together take a few milliseconds. The limit leaves room for a busy computer.
    let is_quick = [whole, pairs, cutting].iter().all(|time| time.as_secs() < 5);
    assert!(is_quick, "{whole:?}, {pairs:?} and {cutting:?}");
}

#[test]
fn one_wrong_hole_among_many_is_found() {
    let refused = outline(&board([98.5, 0.0])).unwrap_err();
    let SketchError::OutlineCrosses { at } = refused else { panic!("{refused}") };
    assert!((at[0] - 98.5).hypot(at[1]) - 2.0 < 1e-6 && at[0].hypot(at[1]) > 99.9, "{at:?}");
}
