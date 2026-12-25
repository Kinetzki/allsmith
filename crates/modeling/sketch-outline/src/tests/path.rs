use allsmith_doc_model::Point2;

use super::{Drawing, round};
use crate::{Path, SketchError, path};

#[test]
fn an_open_path_starts_at_its_end_on_the_plane() {
    let mut draw = Drawing::default();
    let second = draw.line([5.0, 0.0], [5.0, 9.0]);
    let first = draw.line([0.0, 0.0], [5.0, 0.0]);
    let sketch = draw.done();
    let from_left = path(&sketch, |at| at[0], |_| 0.0).unwrap();
    assert_eq!(from_left.entities, [first, second]);
    assert_eq!((from_left.segments[0].start, from_left.segments[1].end), ([0.0, 0.0], [5.0, 9.0]));
    let from_top = path(&sketch, |at| at[1] - 9.0, |_| 0.0).unwrap();
    assert_eq!(from_top.entities, [second, first]);
}

#[test]
fn a_path_with_both_ends_on_the_plane_starts_next_to_the_profile() {
    let mut draw = Drawing::default();
    let left = draw.line([0.0, 0.0], [0.0, 3.0]);
    let over = draw.arc([4.0, 3.0], [8.0, 3.0], [0.0, 3.0]);
    let right = draw.line([8.0, 3.0], [8.0, 0.0]);
    let sketch = draw.done();
    let from = |x: f64| path(&sketch, |at| at[1], |at| (at[0] - x).abs()).unwrap().entities;
    assert_eq!(from(1.0), [left, over, right]);
    assert_eq!(from(7.0), [right, over, left]);
}

#[test]
fn a_closed_path_starts_where_it_crosses_the_plane_next_to_the_profile() {
    let mut draw = Drawing::default();
    let bottom = draw.line([-2.0, -2.0], [2.0, -2.0]);
    let right = draw.arc([2.0, 0.0], [2.0, -2.0], [2.0, 2.0]);
    let top = draw.line([2.0, 2.0], [-2.0, 2.0]);
    let left = draw.arc([-2.0, 0.0], [-2.0, 2.0], [-2.0, -2.0]);
    let sketch = draw.done();
    let ends = |path: &Path| {
        let ends = [path.segments[0].start, path.segments[0].end, path.segments[4].start, path.segments[4].end];
        ends.map(|at| at.map(round))
    };

    let in_a_line = path(&sketch, |at| at[0] - 1.0, |at| (at[1] + 3.0).abs()).unwrap();
    assert_eq!(in_a_line.entities, [bottom, right, top, left, bottom]);
    assert_eq!(ends(&in_a_line), [[1.0, -2.0], [2.0, -2.0], [-2.0, -2.0], [1.0, -2.0]]);

    let in_an_arc = path(&sketch, |at| at[1], |at| (at[0] - 5.0).abs()).unwrap();
    assert_eq!(in_an_arc.entities, [right, top, left, bottom, right]);
    assert_eq!(ends(&in_an_arc), [[4.0, 0.0], [2.0, 2.0], [2.0, -2.0], [4.0, 0.0]]);
}

#[test]
fn a_closed_path_leaves_a_corner_on_the_plane_along_the_steeper_curve() {
    let mut draw = Drawing::default();
    let bottom = draw.line([0.0, 0.0], [4.0, 0.0]);
    let right = draw.line([4.0, 0.0], [4.0, 4.0]);
    let top = draw.line([4.0, 4.0], [0.0, 4.0]);
    let left = draw.line([0.0, 4.0], [0.0, 0.0]);
    let sketch = draw.done();
    let from = |x: f64| path(&sketch, |at| at[1], |at| (at[0] - x).abs()).unwrap().entities;
    assert_eq!(from(0.0), [left, top, right, bottom]);
    assert_eq!(from(4.0), [right, top, left, bottom]);
}

#[test]
fn a_circle_can_start_anywhere() {
    let mut draw = Drawing::default();
    let circle = draw.circle([5.0, 0.0], 3.0);
    let path = path(&draw.done(), |at| at[0] - 5.0, |at| (at[1] + 3.0).abs()).unwrap();
    assert_eq!(path.entities, [circle]);
    let segment = path.segments[0];
    assert_eq!([segment.start, segment.end].map(|at| at.map(round)), [[5.0, -3.0]; 2]);
}

#[test]
fn paths_that_cannot_carry_a_profile_are_named() {
    let height = |at: Point2| at[1];
    let path_of = |draw: Drawing| path(&draw.done(), height, |_| 0.0);

    let mut apart = Drawing::default();
    apart.line([0.0, 0.0], [5.0, 0.0]);
    apart.line([0.0, 1.0], [5.0, 1.0]);
    assert_eq!(path_of(apart), Err(SketchError::BrokenPath));

    let mut away = Drawing::default();
    away.line([0.0, -9.0], [0.0, -3.0]);
    assert_eq!(path_of(away), Err(SketchError::PathStartsAway { gap: 3.0 }));

    let mut above = Drawing::default();
    above.circle([0.0, 10.0], 3.0);
    assert_eq!(path_of(above), Err(SketchError::PathPassesBy { gap: 7.0 }));

    let mut flat = Drawing::default();
    flat.line([0.0, 0.0], [5.0, 0.0]);
    assert_eq!(path_of(flat), Err(SketchError::FlatPath));

    let mut touching = Drawing::default();
    touching.circle([0.0, 3.0], 3.0);
    assert_eq!(path_of(touching), Err(SketchError::FlatPath));

    let hardly = SketchError::PathStartsAway { gap: 2e-5 }.to_string();
    assert!(hardly.ends_with("its nearest end is 0.001 mm away"), "{hardly}");
}
