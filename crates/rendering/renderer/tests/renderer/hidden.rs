//! Bodies that are hidden.

use allsmith_mesh_data::SceneBody;
use allsmith_renderer::{Pick, PickKind, StandardView, Viewport};

use crate::support::{Picture, body, cuboid, moved, renderer};

/// Three parts, of which the first has two bodies. The names of the first two begin almost alike.
fn parts() -> Vec<SceneBody> {
    let bodies = [
        ("1/a:0", [20.0, 20.0, 20.0], [0.0, 0.0, 0.0]),
        ("1/a:1", [5.0, 20.0, 40.0], [20.0, 0.0, 0.0]),
        ("10/a:0", [20.0, 20.0, 30.0], [40.0, 0.0, 0.0]),
        ("2/a:0", [60.0, 10.0, 60.0], [0.0, 20.0, 0.0]),
    ];
    bodies.map(|(id, size, place)| moved(body(id, cuboid(size)), place)).to_vec()
}

fn showing(bodies: Vec<SceneBody>) -> Viewport {
    let mut viewport = Viewport::default();
    viewport.resize(400.0, 400.0, 1.0);
    viewport.set_scene(bodies).unwrap();
    viewport
}

fn hiding(beginnings: &[&str]) -> Viewport {
    let mut viewport = showing(parts());
    viewport.set_hidden(names(beginnings));
    viewport.set_standard_view(StandardView::Isometric);
    viewport
}

fn names(beginnings: &[&str]) -> Vec<String> {
    beginnings.iter().map(ToString::to_string).collect()
}

fn photograph(viewport: &Viewport) -> Picture {
    Picture::decode(&renderer().render_viewport(viewport).expect("the viewport renders"))
}

/// What is found under a net of points.
fn picks(viewport: &Viewport) -> Vec<Option<Pick>> {
    let along = || (0..40).map(|step| f64::from(step) * 10.0 + 5.0);
    along().flat_map(|y| along().map(move |x| (x, y))).map(|(x, y)| viewport.pick(x, y)).collect()
}

#[test]
fn t_render_42_a_hidden_body_is_neither_drawn_nor_picked_nor_framed() {
    let cases: [&[&str]; 6] =
        [&["1/"], &["2/"], &["1/a:1"], &["2/", "10/"], &["1/a:0", "9/", "1/"], &["a name that is not there"]];
    for hidden in cases {
        let is_left = |body: &SceneBody| !hidden.iter().any(|beginning| body.id.starts_with(beginning));
        let mut expected = showing(parts().into_iter().filter(is_left).collect());
        expected.set_standard_view(StandardView::Isometric);
        let shown = hiding(hidden);
        assert_eq!(shown.view_projection(), expected.view_projection(), "framed without {hidden:?}");
        assert_eq!(shown.extent(), expected.extent(), "without {hidden:?}");
        assert_eq!(photograph(&shown).difference(&photograph(&expected)), 0.0, "without {hidden:?}");
        assert_eq!(picks(&shown), picks(&expected), "without {hidden:?}");
    }
}

#[test]
fn t_render_42_what_is_hidden_stays_hidden_until_something_else_is() {
    let mut viewport = hiding(&["1/"]);
    let hidden = photograph(&viewport);
    viewport.set_scene(parts()).unwrap();
    assert_eq!(photograph(&viewport).difference(&hidden), 0.0, "after the scene was loaded again");
    let later = moved(body("1/b:0", cuboid([10.0; 3])), [0.0, -40.0, 0.0]);
    viewport.update_bodies(vec![later]).unwrap();
    assert_eq!(photograph(&viewport).difference(&hidden), 0.0, "with another body of the hidden part");

    viewport.set_scene(parts()).unwrap();
    viewport.set_hidden(names(&["2/"]));
    viewport.fit();
    assert_eq!(photograph(&viewport).difference(&photograph(&hiding(&["2/"]))), 0.0, "another one");
    viewport.set_hidden(Vec::new());
    viewport.fit();
    assert_eq!(photograph(&viewport).difference(&photograph(&hiding(&[]))), 0.0, "all of them again");
}

#[test]
fn t_render_42_all_bodies_can_be_hidden() {
    let mut viewport = hiding(&[]);
    let camera = viewport.camera();
    assert_eq!(viewport.extent(), Some([[0.0; 3], [60.0, 30.0, 60.0]]));
    viewport.set_hidden(names(&["10/", "2/", "1/"]));
    viewport.fit();
    assert_eq!(viewport.camera(), camera, "there is nothing to frame");
    assert_eq!(viewport.extent(), None);
    assert!(picks(&viewport).iter().all(Option::is_none));
    let mut empty = showing(Vec::new());
    empty.set_camera(&camera).unwrap();
    assert_eq!(photograph(&viewport).difference(&photograph(&empty)), 0.0);
}

#[test]
fn t_render_42_a_hidden_body_is_not_highlighted() {
    let pick = |body: &str, kind| Pick { body: body.to_owned(), kind, index: 0 };
    let mut viewport = hiding(&["1/"]);
    let plain = photograph(&viewport);
    let of_hidden = vec![pick("1/a:0", PickKind::Body), pick("1/a:1", PickKind::Edge)];
    viewport.set_highlight(Some(pick("1/a:1", PickKind::Face)), of_hidden);
    assert_eq!(photograph(&viewport).difference(&plain), 0.0);
    viewport.set_hidden(Vec::new());
    viewport.set_highlight(None, Vec::new());
    let shown = photograph(&viewport);
    viewport.set_highlight(None, vec![pick("1/a:0", PickKind::Body)]);
    assert!(photograph(&viewport).difference(&shown) > 0.01, "it can be highlighted again");
}
