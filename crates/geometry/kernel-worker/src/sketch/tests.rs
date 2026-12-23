use allsmith_doc_model::{PlaneRef, SketchEntity};

use super::{path::Path, *};

#[derive(Default)]
struct Drawing(Vec<SketchEntity>);

impl Drawing {
    fn add(&mut self, geometry: SketchGeometry) -> EntityId {
        let id = EntityId::new();
        self.0.push(SketchEntity { id, construction: false, geometry });
        id
    }

    fn point(&mut self, x: f64, y: f64) -> EntityId {
        self.add(SketchGeometry::Point { at: [x, y] })
    }

    fn line(&mut self, from: Point2, to: Point2) -> EntityId {
        let (start, end) = (self.point(from[0], from[1]), self.point(to[0], to[1]));
        self.add(SketchGeometry::Line { start, end })
    }

    fn arc(&mut self, center: Point2, from: Point2, to: Point2) -> EntityId {
        let [center, start, end] = [center, from, to].map(|at| self.point(at[0], at[1]));
        self.add(SketchGeometry::Arc { center, start, end })
    }

    fn circle(&mut self, center: Point2, radius: f64) -> EntityId {
        let center = self.point(center[0], center[1]);
        self.add(SketchGeometry::Circle { center, radius })
    }

    fn done(self) -> Sketch {
        Sketch { plane: PlaneRef::Xy { offset: 0.0 }, entities: self.0, constraints: vec![] }
    }
}

fn areas(outline: &ProfileOutline) -> Vec<Vec<f64>> {
    let area = |line: &allsmith_occt_bridge::Loop| (inside::signed_area(&line.segments) * 1e6).round() / 1e6;
    outline.regions.iter().map(|region| region.loops.iter().map(area).collect()).collect()
}

#[test]
fn loose_curves_in_any_order_and_direction_become_one_loop() {
    let mut draw = Drawing::default();
    let bottom = draw.line([0.0, 0.0], [4.0, 0.0]);
    let left = draw.line([0.0, 0.0], [0.0, 2.0]);
    let top = draw.line([4.0, 2.0], [0.0, 2.0]);
    // Bulges outwards by a half circle of radius 1.
    let right = draw.arc([4.0, 1.0], [4.0, 0.0], [4.0, 2.0]);
    let outline = profile(&draw.done()).unwrap();
    assert_eq!(areas(&outline), [[8.0 + round(std::f64::consts::FRAC_PI_2)]]);
    assert_eq!(outline.entities, [bottom, right, top, left]);
}

fn round(value: f64) -> f64 {
    (value * 1e6).round() / 1e6
}

#[test]
fn loops_nest_into_outlines_and_holes() {
    let mut draw = Drawing::default();
    let innermost = draw.circle([0.0, 0.0], 1.0);
    let hole = draw.circle([0.0, 0.0], 2.0);
    let outer = draw.circle([0.0, 0.0], 3.0);
    let beside = draw.circle([10.0, 0.0], 1.0);
    let outline = profile(&draw.done()).unwrap();
    let disc = |radius: f64| round(std::f64::consts::PI * radius * radius);
    assert_eq!(areas(&outline), [vec![disc(1.0)], vec![disc(3.0), -disc(2.0)], vec![disc(1.0)]]);
    assert_eq!(outline.entities, [innermost, outer, hole, beside]);
}

/// The point lies between the arc and its chord, where the straight pieces alone mislead.
#[test]
fn a_loop_in_the_bulge_of_an_arc_is_inside() {
    let mut draw = Drawing::default();
    draw.arc([0.0, 0.0], [5.0, 0.0], [-5.0, 0.0]);
    draw.line([-5.0, 0.0], [5.0, 0.0]);
    draw.circle([3.3, 3.3], 0.1);
    draw.circle([3.9, 3.9], 0.1);
    let outline = profile(&draw.done()).unwrap();
    let loops: Vec<usize> = outline.regions.iter().map(|region| region.loops.len()).collect();
    assert_eq!(loops, [2, 1], "one circle is a hole of the half disc, the other lies outside");
}

#[test]
fn profiles_that_are_no_simple_loops_are_named() {
    let mut open = Drawing::default();
    open.line([0.0, 0.0], [4.0, 0.0]);
    assert_eq!(profile(&open.done()), Err(SketchError::Open { at: [0.0, 0.0] }));

    let mut fork = Drawing::default();
    for end in [[4.0, 0.0], [0.0, 4.0], [-4.0, 0.0]] {
        fork.line([0.0, 0.0], end);
    }
    assert_eq!(profile(&fork.done()), Err(SketchError::Branch { at: [0.0, 0.0] }));

    let mut only_points = Drawing::default();
    only_points.point(1.0, 1.0);
    assert_eq!(profile(&only_points.done()), Err(SketchError::NoProfile));
}

#[test]
fn construction_curves_shape_nothing() {
    let mut draw = Drawing::default();
    draw.circle([0.0, 0.0], 3.0);
    draw.line([-9.0, 0.0], [9.0, 0.0]);
    draw.0.last_mut().unwrap().construction = true;
    assert_eq!(profile(&draw.done()).unwrap().regions.len(), 1);
}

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

#[test]
fn only_points_that_no_curve_uses_are_free() {
    let mut draw = Drawing::default();
    draw.circle([0.0, 0.0], 3.0);
    let free = draw.point(7.0, 8.0);
    draw.point(1.0, 1.0);
    draw.0.last_mut().unwrap().construction = true;
    assert_eq!(free_points(&draw.done()), [(free, [7.0, 8.0])]);
}

#[test]
fn broken_curves_are_refused() {
    let mut missing = Drawing::default();
    let end = missing.point(0.0, 0.0);
    missing.add(SketchGeometry::Line { start: EntityId::new(), end });
    assert_eq!(check(&missing.done()), Err(SketchError::MissingPoint));

    let mut short = Drawing::default();
    short.line([1.0, 1.0], [1.0, 1.0]);
    assert_eq!(check(&short.done()), Err(SketchError::NoLength));

    let mut uneven = Drawing::default();
    uneven.arc([0.0, 0.0], [1.0, 0.0], [0.0, 2.0]);
    assert_eq!(check(&uneven.done()), Err(SketchError::UnevenArc));
}
