//! Views that are cut open. They are compared with scenes whose bodies really end at the section.

use std::sync::Arc;

use allsmith_mesh_data::{ColorRun, SceneBody, SceneShape};
use allsmith_renderer::{Pick, PickKind, Projection, Section, StandardView, Viewport};

use crate::support::{Builder, Picture, assert_color, body, cuboid, enclosure, moved, over, renderer};

const SIZE: f64 = 400.0;
const PROJECTIONS: [Projection; 2] = [Projection::Orthographic, Projection::Perspective];
const SELECTED_FACE: [u8; 4] = [28, 126, 242, 153];
/// How much of its colour a body has where it is cut.
const CUT_SHADE: f32 = 0.35;

/// Everything beyond `at` along an axis is cut away, or everything before it when `side` is -1.
#[derive(Debug, Clone, Copy)]
struct Across {
    axis: usize,
    at: f32,
    side: f32,
}

impl Across {
    fn section(self) -> Section {
        let mut normal = [0.0; 3];
        normal[self.axis] = self.side;
        Section { normal, distance: self.at * self.side }
    }

    /// From where it is seen straight on.
    fn view(self) -> StandardView {
        let [before, beyond] = [
            [StandardView::Left, StandardView::Right],
            [StandardView::Front, StandardView::Back],
            [StandardView::Bottom, StandardView::Top],
        ][self.axis];
        if self.side < 0.0 { before } else { beyond }
    }

    /// The face of a box that lies in it.
    fn face(self) -> u32 {
        let [before, beyond] = [[3, 1], [0, 2], [4, 5]][self.axis];
        if self.side < 0.0 { before } else { beyond }
    }

    /// What is left of a box that stands upright, and whether the section goes through it.
    fn rest_of(self, block: &SceneBody) -> Option<(SceneBody, bool)> {
        let corners = block.shape.mesh().positions.as_chunks::<3>().0;
        let mut size =
            corners.iter().fold([0.0_f32; 3], |size, corner| [0, 1, 2].map(|axis| size[axis].max(corner[axis])));
        let start = block.transform[12 + self.axis];
        let end = start + size[self.axis];
        let (from, to) = if self.side < 0.0 { (start.max(self.at), end) } else { (start, end.min(self.at)) };
        if from >= to {
            return None;
        }
        size[self.axis] = to - from;
        let mut rest = body(&block.id, cuboid(size));
        (rest.color, rest.transform) = (block.color, block.transform);
        rest.transform[12 + self.axis] = from;
        Some((rest, (from, to) != (start, end)))
    }
}

/// A closed box of plates, and a box inside that stands on its bottom.
fn box_in_a_box() -> Vec<SceneBody> {
    let mut inner = moved(body("inner", cuboid([40.0, 50.0, 60.0])), [30.0, 25.0, 10.0]);
    inner.color = [0.8, 0.3, 0.1, 1.0];
    let mut bodies = enclosure([100.0; 3], 10.0);
    bodies.push(inner);
    bodies
}

fn showing(bodies: Vec<SceneBody>, view: StandardView, projection: Projection) -> Viewport {
    let mut viewport = Viewport::default();
    viewport.resize(SIZE, SIZE, 1.0);
    viewport.set_scene(bodies).unwrap();
    viewport.set_projection(projection);
    viewport.set_standard_view(view);
    viewport
}

/// Seen straight on, without a vanishing point.
fn cut(bodies: Vec<SceneBody>, across: Across) -> Viewport {
    let mut viewport = showing(bodies, across.view(), Projection::Orthographic);
    viewport.set_section(Some(across.section())).unwrap();
    viewport
}

fn photograph(viewport: &Viewport) -> Picture {
    Picture::decode(&renderer().render_viewport(viewport).expect("the viewport renders"))
}

/// What a body looks like where it is cut.
fn cut_color(color: [f32; 4]) -> [u8; 4] {
    let shown = |channel: f32| {
        let share = channel * CUT_SHADE;
        let share = if share <= 0.003_130_8 { share * 12.92 } else { 1.055 * share.powf(1.0 / 2.4) - 0.055 };
        (share * 255.0).round() as u8
    };
    [shown(color[0]), shown(color[1]), shown(color[2]), 255]
}

fn on_screen(viewport: &Viewport, point: [f64; 3]) -> [f64; 2] {
    let matrix = viewport.view_projection().map(f64::from);
    let row = |row: usize| (0..3).map(|axis| matrix[axis * 4 + row] * point[axis]).sum::<f64>() + matrix[12 + row];
    [(row(0) / row(3) + 1.0) / 2.0 * SIZE, (1.0 - row(1) / row(3)) / 2.0 * SIZE]
}

fn pick(body: &str, kind: PickKind, index: u32) -> Pick {
    Pick { body: body.to_owned(), kind, index }
}

const MIDDLE_FROM_ABOVE: Across = Across { axis: 2, at: 50.0, side: 1.0 };

#[test]
fn t_render_41_a_cut_scene_looks_like_one_whose_bodies_end_there_with_the_cut_filled() {
    let all = |at| (0..3).flat_map(move |axis| [1.0, -1.0].map(|side| Across { axis, at, side }));
    for (across, projection) in all(50.0).flat_map(|across| PROJECTIONS.map(|projection| (across, projection))) {
        let bodies = box_in_a_box();
        let rest: Vec<_> = bodies.iter().filter_map(|block| across.rest_of(block)).collect();
        for view in [across.view(), StandardView::Isometric] {
            let context = format!("{across:?}, {view:?}, {projection:?}");
            let mut opened = showing(bodies.clone(), view, projection);
            opened.set_section(Some(across.section())).unwrap();
            let mut expected = showing(rest.iter().map(|(rest, _)| rest.clone()).collect(), view, projection);
            expected.set_camera(&opened.camera()).unwrap();
            let [picture, expected_picture] = [&opened, &expected].map(photograph);
            let mut cut_points = 0;
            for (x, y) in (0..20).flat_map(|row| (0..20).map(move |column| (column * 20 + 10, row * 20 + 10))) {
                let at = [x, y].map(|pixel| f64::from(pixel) + 0.5);
                let found = expected.pick(at[0], at[1]);
                let is_edge = found.as_ref().is_some_and(|found| found.kind == PickKind::Edge);
                if is_edge {
                    continue;
                }
                let cut_body = found.as_ref().filter(|found| found.index == across.face()).and_then(|found| {
                    rest.iter().find(|(rest, is_cut)| *is_cut && rest.id == found.body).map(|(rest, _)| rest)
                });
                let color = cut_body.map_or(expected_picture.at(x, y), |body| cut_color(body.color));
                let actual = picture.at(x, y);
                let is_equal = actual.iter().zip(color).all(|(a, b)| a.abs_diff(b) <= 2);
                assert!(is_equal, "{actual:?} instead of {color:?} at ({x}, {y}): {context}");
                let expected_pick = if cut_body.is_some() { None } else { found };
                assert_eq!(opened.pick(at[0], at[1]), expected_pick, "at ({x}, {y}): {context}");
                cut_points += usize::from(cut_body.is_some());
            }
            let is_seen = view != StandardView::Isometric || (across.side > 0.0) != (across.axis == 1);
            assert_eq!(cut_points > 10, is_seen, "{cut_points} points on cut faces: {context}");
        }
    }
}

#[test]
fn t_render_41_the_cut_of_every_body_has_an_outline() {
    let picture = photograph(&cut(box_in_a_box(), MIDDLE_FROM_ABOVE));
    // The 100 mm cover 86 % of the picture: 28 to 372. In the middle row, the section goes through the left plate, the
    // inner box and the right plate.
    for place in [0.0, 10.0, 30.0, 70.0, 90.0, 100.0] {
        let middle = (28.0 + 3.44 * place) as u32;
        let darkest = (middle - 2..=middle + 2).map(|x| picture.at(x, 200)[1]).min().unwrap();
        assert!(darkest < 70, "at {place} mm: {darkest}");
    }
}

/// 100 x 100 x 40, with a pocket of 40 x 40 x 20 in the bottom.
fn block_with_pocket() -> SceneBody {
    const DOWN: [f32; 3] = [0.0, 0.0, -1.0];
    let mut builder = Builder::default();
    builder.walls([100.0, 100.0, 40.0]);
    builder.quad([[0.0, 0.0, 40.0], [100.0, 0.0, 40.0], [100.0, 100.0, 40.0], [0.0, 100.0, 40.0]], [0.0, 0.0, 1.0]);
    let level = |[left, front]: [f32; 2], [right, back]: [f32; 2], z: f32| {
        [[left, front, z], [left, back, z], [right, back, z], [right, front, z]]
    };
    let around = [
        ([0.0, 0.0], [100.0, 30.0]),
        ([0.0, 70.0], [100.0, 100.0]),
        ([0.0, 30.0], [30.0, 70.0]),
        ([70.0, 30.0], [100.0, 70.0]),
    ];
    for (from, to) in around {
        builder.quad(level(from, to, 0.0), DOWN);
    }
    builder.quad(level([30.0; 2], [70.0; 2], 20.0), DOWN);
    let ring = [[30.0, 30.0], [30.0, 70.0], [70.0, 70.0], [70.0, 30.0]];
    let normals = [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
    builder.box_edges([100.0, 100.0, 40.0]);
    for side in 0..4 {
        let ([ax, ay], [bx, by]) = (ring[side], ring[(side + 1) % 4]);
        builder.quad([[ax, ay, 0.0], [bx, by, 0.0], [bx, by, 20.0], [ax, ay, 20.0]], normals[side]);
        for z in [0.0, 20.0] {
            builder.edge(&[[ax, ay, z], [bx, by, z]]);
        }
        builder.edge(&[[ax, ay, 0.0], [ax, ay, 20.0]]);
    }
    body("block", builder.mesh)
}

/// Checks every pixel of a rectangle, but not where the axis cross stands.
#[track_caller]
fn assert_even(picture: &Picture, color: [u8; 4], [left, right]: [u32; 2], [top, bottom]: [u32; 2]) {
    let places = (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y)));
    for place in places.filter(|(x, y)| *x > 110 || *y < 290) {
        assert_color(picture, place, color);
    }
}

#[test]
fn t_render_41_nothing_behind_a_cut_shines_through_it() {
    let block = block_with_pocket();
    let color = cut_color(block.color);
    for projection in PROJECTIONS {
        let mut viewport = showing(vec![block.clone()], StandardView::Top, projection);
        let mut picture_at = |height: f32| {
            viewport.set_section(Some(Section { normal: [0.0, 0.0, 1.0], distance: height })).unwrap();
            photograph(&viewport)
        };
        assert_even(&picture_at(30.0), color, [45, 355], [45, 355]);
        let through_the_pocket = picture_at(10.0);
        assert_even(&through_the_pocket, color, [60, 340], [60, 110]);
        let empty = photograph(&showing(Vec::new(), StandardView::Top, projection));
        assert_eq!(through_the_pocket.at(200, 200), empty.at(200, 200), "{projection:?}");
    }
}

#[test]
fn t_render_41_a_body_that_touches_the_cut_one_does_not_shine_through() {
    // Turned by an odd angle, so that the triangles that lie on each other have nothing in common.
    let (sin, cos) = 0.3_f32.sin_cos();
    let mut base = body("base", cuboid([300.0, 300.0, 20.0]));
    base.color = [0.9, 0.9, 0.2, 1.0];
    base.transform = [cos, sin, 0., 0., -sin, cos, 0., 0., 0., 0., 1., 0., -60.0, -150.0, -13.7, 1.];
    let top = moved(body("top", cuboid([100.0, 100.0, 50.0])), [0.0, 0.0, 6.3]);
    let color = cut_color(top.color);
    for projection in PROJECTIONS {
        let mut viewport = showing(vec![top.clone()], StandardView::Top, projection);
        viewport.update_bodies(vec![base.clone()]).unwrap();
        viewport.set_section(Some(Section { normal: [0.0, 0.0, 1.0], distance: 30.0 })).unwrap();
        assert_even(&photograph(&viewport), color, [75, 325], [75, 325]);
    }
}

#[test]
fn t_render_41_glass_stays_glass_and_paint_is_only_on_the_outside() {
    let across = Across { axis: 2, at: 30.0, side: 1.0 };
    let mut glass = body("glass", cuboid([60.0; 3]));
    glass.color[3] = 0.4;
    let empty = photograph(&showing(Vec::new(), StandardView::Top, Projection::Orthographic));
    let [red, green, blue, _] = cut_color(glass.color);
    let expected = over([red, green, blue, 102], empty.at(200, 200));
    assert_color(&photograph(&cut(vec![glass], across)), (200, 200), expected);

    let mut plate = body("plate", cuboid([60.0; 3]));
    let paint = vec![ColorRun { color: [200, 52, 52], triangles: 12 }];
    plate.shape = Arc::new(SceneShape::new(plate.shape.mesh().clone(), paint));
    let expected = cut_color(plate.color);
    assert_even(&photograph(&cut(vec![plate], across)), expected, [40, 360], [40, 360]);
}

#[test]
fn t_render_41_a_mirrored_body_is_cut_like_any_other() {
    let across = Across { axis: 0, at: 20.0, side: 1.0 };
    let block = body("block", cuboid([60.0, 40.0, 50.0]));
    let mut mirrored = block.clone();
    (mirrored.transform[0], mirrored.transform[12]) = (-1.0, 60.0);
    for view in [StandardView::Isometric, StandardView::Right, StandardView::Left] {
        let pictures = [&block, &mirrored].map(|body| {
            let mut viewport = cut(vec![body.clone()], across);
            viewport.set_standard_view(view);
            photograph(&viewport)
        });
        let share = pictures[0].difference_beyond(2, &pictures[1]);
        assert!(share < 0.001, "{share} of the picture differs: {view:?}");
    }
}

#[test]
fn t_render_41_a_section_that_only_touches_the_bodies_changes_nothing() {
    let camera = showing(box_in_a_box(), StandardView::Isometric, Projection::Perspective).camera();
    let picture = |bodies: Vec<SceneBody>, section: Option<Section>| {
        let mut viewport = showing(bodies, StandardView::Isometric, Projection::Perspective);
        viewport.set_camera(&camera).unwrap();
        viewport.set_section(section).unwrap();
        photograph(&viewport)
    };
    let (whole, empty) = (picture(box_in_a_box(), None), picture(Vec::new(), None));
    for axis in 0..3 {
        let across = |at, side| Some(Across { axis, at, side }.section());
        for section in [across(100.0, 1.0), across(250.0, 1.0), across(0.0, -1.0)] {
            assert_eq!(picture(box_in_a_box(), section).difference(&whole), 0.0, "{section:?}");
        }
        for section in [across(0.0, 1.0), across(-30.0, 1.0), across(100.0, -1.0)] {
            assert_eq!(picture(box_in_a_box(), section).difference(&empty), 0.0, "{section:?}");
        }
    }
    // Where two bodies touch, the lower one is whole.
    let blocks = || vec![body("a", cuboid([60.0, 60.0, 20.0])), moved(body("b", cuboid([50.0; 3])), [0.0, 0.0, 20.0])];
    let section = Section { normal: [0.0, 0.0, 1.0], distance: 20.0 };
    let share = picture(blocks(), Some(section)).difference_beyond(2, &picture(vec![blocks().remove(0)], None));
    assert!(share < 0.001, "{share} of the picture differs");
}

#[test]
fn t_render_41_a_section_holds_until_the_next_one() {
    let fresh = |at| photograph(&cut(box_in_a_box(), Across { at, ..MIDDLE_FROM_ABOVE }));
    let mut viewport = cut(box_in_a_box(), MIDDLE_FROM_ABOVE);
    let middle = photograph(&viewport);
    viewport.set_scene(box_in_a_box()).unwrap();
    assert_eq!(photograph(&viewport).difference(&middle), 0.0, "after the scene was loaded again");
    for at in [30.0, 65.0] {
        viewport.set_section(Some(Across { at, ..MIDDLE_FROM_ABOVE }.section())).unwrap();
        assert_eq!(photograph(&viewport).difference(&fresh(at)), 0.0, "moved to {at}");
    }
    let useless = [([0.0; 3], 10.0), ([f32::NAN, 0.0, 1.0], 10.0), ([0.0, 0.0, 1.0], f32::INFINITY)];
    for (normal, distance) in useless {
        assert!(viewport.set_section(Some(Section { normal, distance })).is_err(), "{normal:?}, {distance}");
        assert_eq!(photograph(&viewport).difference(&fresh(65.0)), 0.0, "{normal:?}, {distance}");
    }
    let doubled = Section { normal: [0.0, 0.0, 7.5], distance: 30.0 };
    viewport.set_section(Some(doubled)).unwrap();
    assert_eq!(photograph(&viewport).difference(&fresh(30.0)), 0.0, "the length of the normal does not count");

    let mut other = body("inner", cuboid([40.0, 50.0, 45.0]));
    other = moved(other, [20.0, 25.0, 10.0]);
    viewport.update_bodies(vec![other.clone()]).unwrap();
    let mut changed = enclosure([100.0; 3], 10.0);
    changed.push(other);
    let expected = photograph(&cut(changed, Across { at: 30.0, ..MIDDLE_FROM_ABOVE }));
    assert_eq!(photograph(&viewport).difference(&expected), 0.0, "with another body");

    viewport.set_scene(box_in_a_box()).unwrap();
    viewport.set_section(None).unwrap();
    let whole = photograph(&showing(box_in_a_box(), StandardView::Top, Projection::Orthographic));
    assert_eq!(photograph(&viewport).difference(&whole), 0.0, "taken away");
}

#[test]
fn t_render_41_bodies_on_their_way_are_cut_where_they_are_shown() {
    let way = [0.0, 0.0, 40.0];
    let section = Across { axis: 0, at: 50.0, side: 1.0 };
    let mut pulled = cut(box_in_a_box(), section);
    pulled.set_ways([("top".to_owned(), way), ("inner".to_owned(), way)].into()).unwrap();
    pulled.explode(0.5);
    let standing = box_in_a_box().into_iter().map(|body| {
        let is_moved = ["top", "inner"].contains(&body.id.as_str());
        if is_moved { moved(body, [0.0, 0.0, 20.0]) } else { body }
    });
    let mut expected = cut(standing.collect(), section);
    for viewport in [&mut pulled, &mut expected] {
        viewport.set_standard_view(StandardView::Right);
    }
    assert_eq!(photograph(&pulled).difference(&photograph(&expected)), 0.0);
}

#[test]
fn t_render_41_highlights_colour_a_cut_body_but_not_the_cut_of_a_single_face() {
    let mut viewport = cut(box_in_a_box(), MIDDLE_FROM_ABOVE);
    let inner = cut_color([0.8, 0.3, 0.1, 1.0]);
    let mut color_with = |selected: Vec<Pick>| {
        viewport.set_highlight(None, selected);
        photograph(&viewport)
    };
    assert_color(&color_with(Vec::new()), (200, 200), inner);
    let body = color_with(vec![pick("inner", PickKind::Body, 0)]);
    assert_color(&body, (200, 200), over(SELECTED_FACE, inner));
    // Its bottom lies behind the cut, and that of the box is seen beside it.
    let faces = color_with(vec![pick("inner", PickKind::Face, 4), pick("bottom", PickKind::Face, 5)]);
    assert_color(&faces, (200, 200), inner);
    assert_ne!(faces.at(90, 200), body.at(90, 200));
}

#[test]
fn t_render_41_zooming_keeps_the_point_of_a_cut_in_place() {
    let across = Across { axis: 0, at: 50.0, side: 1.0 };
    let mut viewport = showing(box_in_a_box(), StandardView::Right, Projection::Perspective);
    viewport.set_section(Some(across.section())).unwrap();
    let on_the_cut = [50.0, 60.0, 60.0];
    let [x, y] = on_screen(&viewport, on_the_cut);
    viewport.zoom(4.0, x, y);
    let [new_x, new_y] = on_screen(&viewport, on_the_cut);
    assert!((new_x - x).abs() < 0.1 && (new_y - y).abs() < 0.1, "from ({x}, {y}) to ({new_x}, {new_y})");
}
