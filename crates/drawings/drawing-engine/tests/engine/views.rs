//! Which way each view looks, and where it lands on the sheet.

use crate::support::*;
use allsmith_doc_model::{DisplayUnits, InstanceId, Point2, ProjectionAngle, Transform, ViewDirection, ViewSide};
use allsmith_drawing_engine::render;
use allsmith_sheet_model::{RenderedView, ViewOutcome};

const BLOCK: [f64; 3] = [40.0, 20.0, 10.0];

/// A direction, its `toward_viewer` and `up`, and the paper offsets of the block's upper and lower
/// hole rim from the view centre.
type ExpectedView = (ViewDirection, [f64; 3], [f64; 3], [Point2; 2]);

/// The rims lie at (10, -5, 5) and (10, -5, -5) from the block's middle.
fn expected_views() -> Vec<ExpectedView> {
    let (half, third, sixth) = (2f64.sqrt(), 3f64.sqrt(), 6f64.sqrt());
    vec![
        (ViewDirection::Front, [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [[10.0, 5.0], [10.0, -5.0]]),
        (ViewDirection::Back, [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [[-10.0, 5.0], [-10.0, -5.0]]),
        (ViewDirection::Right, [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [[-5.0, 5.0], [-5.0, -5.0]]),
        (ViewDirection::Left, [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [[5.0, 5.0], [5.0, -5.0]]),
        (ViewDirection::Top, [0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [[10.0, -5.0], [10.0, -5.0]]),
        (ViewDirection::Bottom, [0.0, 0.0, -1.0], [0.0, -1.0, 0.0], [[10.0, 5.0], [10.0, 5.0]]),
        (
            ViewDirection::Isometric,
            [1.0 / third, -1.0 / third, 1.0 / third],
            [-1.0 / sixth, 1.0 / sixth, 2.0 / sixth],
            [[5.0 / half, -5.0 / sixth], [5.0 / half, -25.0 / sixth]],
        ),
    ]
}

fn expected_rims(direction: ViewDirection) -> [Point2; 2] {
    expected_views().into_iter().find(|(d, ..)| *d == direction).unwrap().3
}

/// The middles of the hole's rims, which are the last two lines of the test block.
fn rims(view: &RenderedView) -> [Point2; 2] {
    let lines = visible(view);
    [&lines[12], &lines[13]].map(|rim| {
        let sum = rim[..72].iter().fold([0.0, 0.0], |sum, p| [sum[0] + p[0], sum[1] + p[1]]);
        [sum[0] / 72.0, sum[1] / 72.0]
    })
}

fn assert_shows(view: &RenderedView, direction: ViewDirection, scale: f64, what: &str) {
    for (actual, expected) in rims(view).into_iter().zip(expected_rims(direction)) {
        let expected = [view.position[0] + expected[0] * scale, view.position[1] + expected[1] * scale];
        assert_close(actual, expected, what);
    }
    for (actual, height) in rims(view).into_iter().zip([10.0, 0.0]) {
        assert_close(on_paper(view, [30.0, 5.0, height], scale), actual, &format!("{what}, found from the model"));
    }
}

/// Where a reader of the sheet expects a point of the model.
fn on_paper(view: &RenderedView, point: [f64; 3], scale: f64) -> Point2 {
    let ViewOutcome::Drawn { model_origin, .. } = &view.outcome else { panic!("the view failed") };
    let axes = view.axes.expect("a drawn view has axes");
    let along = |axis: [f64; 3]| axis.iter().zip(point).map(|(a, b)| a * b).sum::<f64>() * scale;
    [model_origin[0] + along(axes.right), model_origin[1] + along(axes.up)]
}

#[test]
fn t_draw_01_base_views_ask_the_kernel_for_matching_directions() {
    for (direction, toward_viewer, up, _) in expected_views() {
        let drawing = drawing(vec![view(1, [100.0, 100.0], base(direction))], vec![]);
        let (sheet, kernel) = render_with(&drawing, &Model::part(block(BLOCK, 3.0)));

        let requests = kernel.views();
        assert_eq!(requests.len(), 1, "one kernel call per view");
        for axis in 0..3 {
            assert!((requests[0].toward_viewer[axis] - toward_viewer[axis]).abs() < 1e-12, "{direction:?}");
            assert!((requests[0].up[axis] - up[axis]).abs() < 1e-12, "{direction:?}");
        }
        assert_eq!(requests[0].section, None);
        assert_shows(&sheet.views[0], direction, 1.0, &format!("{direction:?}"));
    }
}

#[test]
fn t_draw_01_projected_views_follow_the_projection_angle() {
    use ProjectionAngle::{First, Third};
    use ViewDirection::{Bottom, Left, Right, Top};
    for (projection, side, shows) in [
        (Third, ViewSide::Right, Right),
        (Third, ViewSide::Left, Left),
        (Third, ViewSide::Above, Top),
        (Third, ViewSide::Below, Bottom),
        (First, ViewSide::Right, Left),
        (First, ViewSide::Left, Right),
        (First, ViewSide::Above, Bottom),
        (First, ViewSide::Below, Top),
    ] {
        let mut drawing = drawing(
            vec![view(1, [200.0, 150.0], base(ViewDirection::Front)), view(2, [300.0, 250.0], projected(1, side))],
            vec![],
        );
        drawing.sheet.projection = projection;
        let (sheet, _) = render_with(&drawing, &Model::part(block(BLOCK, 3.0)));
        let expected = match side {
            ViewSide::Left | ViewSide::Right => [300.0, 150.0],
            ViewSide::Above | ViewSide::Below => [200.0, 250.0],
        };
        assert_eq!(sheet.views[1].position, expected, "{projection:?} {side:?}");
        assert_shows(&sheet.views[1], shows, 1.0, &format!("{projection:?} {side:?}"));
    }
}

/// Seen from the right of the top view, model Z runs to the left and Y stays up.
#[test]
fn t_draw_01_projected_views_can_start_from_any_view() {
    let mut drawing = drawing(
        vec![view(1, [100.0, 100.0], base(ViewDirection::Top)), view(2, [200.0, 0.0], projected(1, ViewSide::Right))],
        vec![],
    );
    drawing.sheet.projection = ProjectionAngle::Third;
    let (sheet, _) = render_with(&drawing, &Model::part(block(BLOCK, 3.0)));
    let [upper, lower] = rims(&sheet.views[1]);
    assert_close(upper, [195.0, 95.0], "upper rim");
    assert_close(lower, [205.0, 95.0], "lower rim");
}

#[test]
fn t_draw_01_chained_views_stay_aligned_even_when_listed_before_their_parent() {
    let mut drawing = drawing(
        vec![
            view(3, [320.0, 999.0], projected(2, ViewSide::Right)),
            view(2, [250.0, -999.0], projected(1, ViewSide::Right)),
            view(1, [120.0, 80.0], base(ViewDirection::Front)),
        ],
        vec![],
    );
    drawing.sheet.projection = ProjectionAngle::Third;
    let (sheet, _) = render_with(&drawing, &Model::part(block(BLOCK, 3.0)));
    let positions: Vec<Point2> = sheet.views.iter().map(|view| view.position).collect();
    assert_eq!(positions, [[320.0, 80.0], [250.0, 80.0], [120.0, 80.0]]);
    assert_shows(&sheet.views[0], ViewDirection::Back, 1.0, "right of the right view is the back");
    assert_shows(&sheet.views[1], ViewDirection::Right, 1.0, "right view");
}

/// The parent shows only half of the height, so centring both views would shift them apart.
#[test]
fn t_draw_01_views_align_by_model_point_when_the_parent_shows_less() {
    let model = Model::part(block(BLOCK, 3.0));
    let mut kernel = FakeKernel::of(&model);
    kernel.answer = Box::new(|request| {
        let lower_half = vec![vec![[0.0, 0.0], [40.0, 0.0], [40.0, 5.0], [0.0, 5.0], [0.0, 0.0]]];
        request.section.is_some().then(|| {
            Ok(allsmith_kernel_proto::KernelResponse::View(allsmith_kernel_proto::ProjectedView {
                visible: lower_half.clone(),
                cut_faces: vec![lower_half],
                ..Default::default()
            }))
        })
    });
    let drawing = drawing(
        vec![
            view(1, [0.0, 0.0], base(ViewDirection::Front)),
            view(2, [100.0, 100.0], section(1, [0.0, 10.0, 0.0], [0.0, -1.0, 0.0])),
            view(3, [200.0, 0.0], projected(2, ViewSide::Right)),
        ],
        vec![],
    );
    let sheet = render(&drawing, DisplayUnits::Millimeters, &model, &kernel).unwrap();
    assert_close(visible(&sheet.views[1])[0][0], [80.0, 97.5], "model origin in the section");
    assert_close(on_paper(&sheet.views[1], [0.0; 3], 1.0), [80.0, 97.5], "reported origin of the section");
    // The first line of the block runs along its bottom, where Z is 0.
    let bottom = visible(&sheet.views[2])[0][0];
    assert!((bottom[1] - 97.5).abs() < 1e-9, "{bottom:?} is level with the section's bottom");
    assert_eq!(sheet.views[2].position, [200.0, 100.0]);
}

#[test]
fn t_draw_01_views_scale_around_their_centre() {
    for scale in [0.5, 1.0, 2.0] {
        let mut drawing = drawing(vec![view(1, [50.0, 60.0], base(ViewDirection::Front))], vec![]);
        drawing.sheet.scale = scale;
        let (sheet, _) = render_with(&drawing, &Model::part(block(BLOCK, 3.0)));
        assert_shows(&sheet.views[0], ViewDirection::Front, scale, &format!("scale {scale}"));
        let lower_left = visible(&sheet.views[0])[0][0];
        assert_close(lower_left, [50.0 - 20.0 * scale, 60.0 - 5.0 * scale], "lower left corner");
    }
}

#[test]
fn t_draw_01_assemblies_are_drawn_with_every_part_in_place() {
    let moved = Transform { translation: [60.0, 0.0, 0.0], ..Transform::IDENTITY };
    let part = |transform| TestPart { instance: Some(InstanceId::new()), topology: block(BLOCK, 3.0), transform };
    let model = Model { parts: vec![part(Transform::IDENTITY), part(moved)], ..Model::default() };
    let drawing = drawing(vec![view(1, [0.0, 0.0], base(ViewDirection::Front))], vec![]);
    let (sheet, kernel) = render_with(&drawing, &model);

    let requests = kernel.requests.lock().unwrap();
    let items: Vec<_> = requests[0].0.iter().map(|item| (item.state, item.transform)).collect();
    assert_eq!(items, [(state(0), Transform::IDENTITY), (state(1), moved)]);
    assert_close(visible(&sheet.views[0])[0][0], [-50.0, -5.0], "first block starts at the left");
    assert_close(visible(&sheet.views[0])[14][0], [10.0, -5.0], "second block starts 60 further");
}

#[test]
fn t_draw_08_a_view_and_those_that_come_from_it_show_an_assembly_pulled_apart() {
    let [below, above] = [(); 2].map(|()| InstanceId::new());
    let at = |z| Transform { translation: [0.0, 0.0, z], ..Transform::IDENTITY };
    let part = |instance, z| TestPart { instance: Some(instance), topology: block(BLOCK, 3.0), transform: at(z) };
    // The second and the third belong to the same instance, like a board and a component on it.
    let parts = vec![part(below, 0.0), part(above, 10.0), part(above, 20.0)];
    let model = Model { parts, ways: [(above, [0.0, 0.0, 30.0])].into(), ..Model::default() };
    let mut kernel = FakeKernel::of(&model);
    kernel.cut_faces = vec![vec![vec![[20.0, 0.0, 0.0], [20.0, 20.0, 0.0], [20.0, 20.0, 10.0]]]];

    for share in [0.0, 0.5, 1.0] {
        let views = vec![
            view(1, [0.0, 0.0], exploded(ViewDirection::Front, share)),
            view(2, [100.0, 0.0], projected(1, ViewSide::Right)),
            view(3, [0.0, 100.0], section(2, [20.0, 0.0, 0.0], [1.0, 0.0, 0.0])),
            view(4, [100.0, 100.0], exploded(ViewDirection::Isometric, share)),
            view(5, [200.0, 100.0], exploded(ViewDirection::Front, 0.0)),
        ];
        kernel.requests.lock().unwrap().clear();
        let sheet = render(&drawing(views, vec![]), DisplayUnits::Millimeters, &model, &kernel).unwrap();
        let requests = kernel.requests.lock().unwrap();
        for (index, (items, asked)) in requests.iter().enumerate() {
            let moved = if index == 4 { 0.0 } else { 30.0 * share };
            let places: Vec<_> = items.iter().map(|item| item.transform).collect();
            assert_eq!(places, [at(0.0), at(10.0 + moved), at(20.0 + moved)], "view {} at {share}", index + 1);
            assert_eq!(asked.section.map(|plane| plane.origin), (index == 2).then_some([20.0, 0.0, 0.0]));
            let ViewOutcome::Drawn { placements, .. } = &sheet.views[index].outcome else { panic!("{sheet:?}") };
            assert_eq!(*placements, [(below, at(0.0)), (above, at(10.0 + moved))].into(), "view {}", index + 1);
        }
        assert_eq!(requests.len(), 5);
    }
}
