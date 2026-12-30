//! One view that cannot be drawn never takes the others with it.

use crate::support::*;
use allsmith_doc_model::{DisplayUnits, ViewDirection, ViewSide};
use allsmith_drawing_engine::render;
use allsmith_kernel_proto::{KernelError, KernelResponse, ProjectedView};
use allsmith_sheet_model::ViewOutcome;

fn three_views() -> allsmith_doc_model::Drawing {
    drawing(
        vec![
            view(1, [100.0, 100.0], base(ViewDirection::Front)),
            view(2, [200.0, 0.0], projected(1, ViewSide::Right)),
            view(3, [0.0, 200.0], projected(1, ViewSide::Above)),
        ],
        vec![],
    )
}

#[test]
fn t_draw_05_a_kernel_error_fails_only_its_view() {
    for (error, reason) in [
        (KernelError::Crash, "the geometry worker crashed"),
        (KernelError::Timeout, "the geometry operation took too long"),
    ] {
        let model = Model::part(block([40.0, 20.0, 10.0], 3.0));
        let mut kernel = FakeKernel::of(&model);
        kernel.answer = Box::new(move |view| (view.toward_viewer == [0.0, -1.0, 0.0]).then(|| Err(error.clone())));
        let sheet = render(&three_views(), DisplayUnits::Millimeters, &model, &kernel).unwrap();
        assert_eq!(failure(&sheet.views[0]), reason);
        visible(&sheet.views[1]);
        visible(&sheet.views[2]);
        assert_eq!(sheet.views[1].position, [200.0, 100.0], "still aligned with the failed parent");
        assert_eq!(sheet.views[2].position, [100.0, 200.0]);
    }
}

#[test]
fn t_draw_05_unusable_kernel_answers_fail_the_view() {
    let nothing = ProjectedView::default();
    let invalid = ProjectedView { visible: vec![vec![[0.0, 0.0], [f64::NAN, 1.0]]], ..ProjectedView::default() };
    for (answer, reason) in [
        (KernelResponse::View(nothing), "the model has nothing to draw"),
        (KernelResponse::View(invalid), "the geometry worker gave invalid coordinates"),
        (KernelResponse::Pong, "the geometry worker gave an unexpected answer"),
    ] {
        let model = Model::part(block([40.0, 20.0, 10.0], 3.0));
        let mut kernel = FakeKernel::of(&model);
        kernel.answer = Box::new(move |_| Some(Ok(answer.clone())));
        let sheet = render(&three_views(), DisplayUnits::Millimeters, &model, &kernel).unwrap();
        assert_eq!(failure(&sheet.views[0]), reason);
    }
}

#[test]
fn t_draw_05_a_model_that_cannot_be_drawn_fails_its_view_with_the_reason() {
    let model = Model { error: Some("the part was deleted".to_owned()), ..Model::default() };
    let (sheet, kernel) = render_with(&three_views(), &model);
    assert_eq!(failure(&sheet.views[0]), "the part was deleted");
    assert!(kernel.views().is_empty());

    let (sheet, _) = render_with(&three_views(), &Model::default());
    assert_eq!(failure(&sheet.views[0]), "the model is empty");
}

#[test]
fn t_draw_05_missing_and_looping_parents_fail_only_the_views_that_depend_on_them() {
    let drawing = drawing(
        vec![
            view(1, [100.0, 100.0], base(ViewDirection::Front)),
            view(2, [0.0, 0.0], projected(99, ViewSide::Right)),
            view(3, [0.0, 0.0], projected(2, ViewSide::Right)),
            view(4, [0.0, 0.0], projected(5, ViewSide::Right)),
            view(5, [0.0, 0.0], projected(4, ViewSide::Left)),
            view(6, [0.0, 0.0], projected(6, ViewSide::Left)),
            view(7, [0.0, 0.0], projected(4, ViewSide::Left)),
        ],
        vec![],
    );
    let (sheet, _) = render_with(&drawing, &Model::part(block([40.0, 20.0, 10.0], 3.0)));
    let reasons: Vec<&str> = sheet.views[1..].iter().map(failure).collect();
    assert_eq!(
        reasons,
        [
            "its parent view does not exist",
            "its parent view cannot be placed",
            "its parent views form a loop",
            "its parent views form a loop",
            "its parent views form a loop",
            "its parent view cannot be placed",
        ]
    );
    assert!(matches!(sheet.views[0].outcome, ViewOutcome::Drawn { .. }));
}

#[test]
fn t_draw_05_a_scale_that_is_not_positive_fails_every_view() {
    for scale in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let mut drawing = three_views();
        drawing.sheet.scale = scale;
        let (sheet, _) = render_with(&drawing, &Model::part(block([40.0, 20.0, 10.0], 3.0)));
        assert!(sheet.views.iter().all(|view| failure(view) == "the sheet scale must be above 0"), "{scale}");
    }
}
