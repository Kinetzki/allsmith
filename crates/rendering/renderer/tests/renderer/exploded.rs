//! Bodies on their way while an assembly is pulled apart.

use std::collections::BTreeMap;

use allsmith_mesh_data::SceneBody;
use allsmith_renderer::{Pick, PickKind, StandardView, Viewport};

use crate::support::{Picture, body, cuboid, moved, renderer};

const LID: [f32; 3] = [10.0, 0.0, 40.0];
const FOOT: [f32; 3] = [0.0, 0.0, -30.0];
const SIZE: f64 = 400.0;

/// A base, a lid and a foot, and a part whose name begins almost like that of the lid. `share` is how much of their
/// ways the lid and the foot have gone.
fn assembly(share: f32) -> Vec<SceneBody> {
    let bodies = [
        ("base/0", [60.0, 20.0, 10.0], [0.0; 3], [0.0; 3]),
        ("base/1", [10.0, 20.0, 10.0], [60.0, 0.0, 0.0], [0.0; 3]),
        ("lid/0", [30.0, 20.0, 5.0], [0.0, 0.0, 10.0], LID),
        ("lid/1", [20.0, 20.0, 5.0], [0.0, 0.0, 15.0], LID),
        ("lid2/0", [20.0, 20.0, 5.0], [40.0, 0.0, 10.0], [0.0; 3]),
        ("foot/0", [10.0, 20.0, 5.0], [0.0, 0.0, -5.0], FOOT),
    ];
    let shown = |(id, size, place, way): (&str, _, _, [f32; 3])| {
        moved(moved(body(id, cuboid(size)), place), way.map(|value| value * share))
    };
    bodies.map(shown).to_vec()
}

fn ways() -> BTreeMap<String, [f32; 3]> {
    BTreeMap::from([("lid/".to_owned(), LID), ("foot/".to_owned(), FOOT)])
}

fn showing(bodies: Vec<SceneBody>) -> Viewport {
    let mut viewport = Viewport::default();
    viewport.resize(SIZE, SIZE, 1.0);
    viewport.set_scene(bodies).unwrap();
    viewport
}

/// The same picture twice, framed from the front: a scene that is pulled apart so far, and one whose bodies really
/// stand there.
fn twins(share: f32) -> [Viewport; 2] {
    let mut pulled = showing(assembly(0.0));
    pulled.set_ways(ways()).unwrap();
    pulled.explode(share.into());
    let mut twins = [pulled, showing(assembly(share))];
    for viewport in &mut twins {
        viewport.set_standard_view(StandardView::Front);
    }
    twins
}

fn photograph(viewport: &Viewport) -> Picture {
    Picture::decode(&renderer().render_viewport(viewport).expect("the viewport renders"))
}

/// What is found under a net of points.
fn picks(viewport: &Viewport) -> Vec<Option<Pick>> {
    let along = || (0..80).map(|step| f64::from(step) * 5.0 + 2.5);
    along().flat_map(|y| along().map(move |x| (x, y))).map(|(x, y)| viewport.pick(x, y)).collect()
}

/// Where a point of the model is in the picture.
fn on_screen(viewport: &Viewport, point: [f64; 3]) -> [f64; 2] {
    let matrix = viewport.view_projection().map(f64::from);
    let row = |row: usize| (0..3).map(|axis| matrix[axis * 4 + row] * point[axis]).sum::<f64>() + matrix[12 + row];
    [(row(0) / row(3) + 1.0) / 2.0 * SIZE, (1.0 - row(1) / row(3)) / 2.0 * SIZE]
}

#[test]
fn t_render_11_bodies_are_shown_at_their_share_of_the_way() {
    let mut viewport = showing(assembly(1.0));
    viewport.set_standard_view(StandardView::Front);
    let mut photograph_at = |share: f32| {
        viewport.set_scene(assembly(share)).unwrap();
        photograph(&viewport)
    };
    let shares = [0.0, 0.5, 1.0];
    let expected = shares.map(&mut photograph_at);
    let together = photograph_at(0.0);
    viewport.set_ways(ways()).unwrap();
    for (share, expected) in shares.into_iter().zip(expected) {
        viewport.explode(share.into());
        let shown = photograph(&viewport);
        assert_eq!(shown.difference(&expected), 0.0, "at {share}");
        assert_eq!(shown.difference(&together) > 0.01, share > 0.0, "at {share}");
    }
}

#[test]
fn t_render_12_parts_are_framed_picked_and_zoomed_to_where_they_are_shown() {
    for share in [0.0, 0.4, 1.0] {
        let mut twins = twins(share);
        let [pulled, expected] = &twins;
        assert_eq!(pulled.view_projection(), expected.view_projection(), "framed at {share}");
        assert_eq!(picks(pulled), picks(expected), "at {share}");

        let lid = [15.0 + 10.0 * f64::from(share), 0.0, 12.5 + 40.0 * f64::from(share)];
        let [x, y] = on_screen(pulled, lid);
        assert_eq!(pulled.pick(x, y).map(|pick| pick.body).as_deref(), Some("lid/0"), "at {share}");
        let [x_before, y_before] = on_screen(pulled, [15.0, 0.0, 12.5]);
        assert_eq!(pulled.pick(x_before, y_before).is_some(), share == 0.0, "where the lid was, at {share}");

        for viewport in &mut twins {
            viewport.zoom(3.0, x, y);
        }
        let [pulled, expected] = &twins;
        assert_eq!(pulled.view_projection(), expected.view_projection(), "zoomed at {share}");
        assert_eq!(on_screen(pulled, lid).map(f64::round), [x, y].map(f64::round), "zoomed at {share}");
    }
}

#[test]
fn t_render_12_highlights_and_camera_stay_and_new_bodies_are_on_their_way_at_once() {
    let face = |body: &str| Pick { body: body.to_owned(), kind: PickKind::Face, index: 0 };
    let [mut pulled, mut expected] = twins(1.0);
    let camera = pulled.view_projection();
    for viewport in [&mut pulled, &mut expected] {
        viewport.set_highlight(Some(face("foot/0")), vec![face("lid/0"), face("base/0")]);
    }
    let lit = photograph(&expected);
    pulled.explode(0.3);
    pulled.explode(1.0);
    pulled.set_ways(ways()).unwrap();
    assert_eq!(photograph(&pulled).difference(&lit), 0.0, "what is highlighted moves along");

    // The first is new, the second stands in another place than before.
    let changed = [
        moved(body("lid/2", cuboid([5.0, 20.0, 5.0])), [50.0, 0.0, 20.0]),
        moved(body("foot/0", cuboid([10.0, 20.0, 5.0])), [20.0, 0.0, -5.0]),
    ];
    pulled.update_bodies(changed.to_vec()).unwrap();
    let [lid, foot] = changed;
    expected.update_bodies(vec![moved(lid, LID), moved(foot, FOOT)]).unwrap();
    let shown = photograph(&pulled);
    assert_eq!(shown.difference(&photograph(&expected)), 0.0);
    assert!(shown.difference(&lit) > 0.0);
    assert_eq!(picks(&pulled), picks(&expected));
    assert_eq!(pulled.view_projection(), camera);
}

#[test]
fn t_render_13_a_share_that_is_not_right_is_limited_or_ignored() {
    let cases = [
        (-1.0, 0.0),
        (2.0, 1.0),
        (f64::INFINITY, 1.0),
        (f64::NEG_INFINITY, 0.0),
        // Ignored, so that it stays where it was.
        (f64::NAN, 0.5),
    ];
    for (share, as_if) in cases {
        let [mut pulled, expected] = twins(as_if);
        pulled.explode(0.5);
        pulled.explode(share);
        assert_eq!(picks(&pulled), picks(&expected), "{share}");
        assert_eq!(pulled.view_projection(), expected.view_projection(), "{share}");
    }
}

#[test]
fn t_render_13_ways_that_are_not_right_are_refused_and_the_old_ones_kept() {
    let [mut pulled, expected] = twins(1.0);
    for damage in [f32::INFINITY, f32::NEG_INFINITY, f32::NAN] {
        let damaged = BTreeMap::from([("base/".to_owned(), [0.0, 0.0, 5.0]), ("lid/".to_owned(), [0.0, damage, 0.0])]);
        let refusal = pulled.set_ways(damaged).unwrap_err().to_string();
        assert!(refusal.contains("lid/"), "{refusal}");
        pulled.explode(1.0);
        assert_eq!(picks(&pulled), picks(&expected), "{damage}");
    }
    let with_strangers = ways().into_iter().chain([("nobody/".to_owned(), [9.0; 3]), ("zz".to_owned(), [9.0; 3])]);
    pulled.set_ways(with_strangers.collect()).unwrap();
    assert_eq!(picks(&pulled), picks(&expected));
}
