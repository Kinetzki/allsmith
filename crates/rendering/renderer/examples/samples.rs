//! Writes pictures to look at after a change to shading or line drawing:
//! `cargo run -p allsmith-renderer --example samples -- <folder>`

use std::{error::Error, path::PathBuf};

use allsmith_flat_scene::FlatScene;
use allsmith_renderer::{
    FlatViewport, Guide, OffscreenRenderer, Pick, PickKind, Pose, Projection, Section, StandardView, ViewSpec, Viewport,
};

#[path = "../tests/renderer/support/boards.rs"]
mod boards;
#[path = "../tests/renderer/support/components.rs"]
#[allow(dead_code, reason = "the tests use the rest")]
mod components;
#[path = "../tests/renderer/support/shapes.rs"]
#[allow(dead_code, reason = "the tests use the rest")]
mod shapes;

use boards::large_board;
use components::board_with_components;
use shapes::{body, cuboid, cuboid_with_hole, enclosure, large_assembly, moved, ribs};

fn main() -> Result<(), Box<dyn Error>> {
    let folder = PathBuf::from(std::env::args_os().nth(1).ok_or("name a folder for the pictures")?);
    std::fs::create_dir_all(&folder)?;
    let renderer = OffscreenRenderer::new()?;

    let block = body("block", cuboid_with_hole([60.0, 40.0, 25.0], 12.0, 64));
    for from in
        [StandardView::Isometric, StandardView::Front, StandardView::Right, StandardView::Top, StandardView::Bottom]
    {
        for projection in [Projection::Orthographic, Projection::Perspective] {
            let png =
                renderer.render_png(std::slice::from_ref(&block), &ViewSpec::Fit { from, projection }, 800, 600)?;
            std::fs::write(folder.join(format!("block-{from:?}-{projection:?}.png").to_lowercase()), png)?;
        }
    }
    let view = ViewSpec::Fit { from: StandardView::Isometric, projection: Projection::Perspective };
    std::fs::write(folder.join("assembly.png"), renderer.render_png(&large_assembly(), &view, 1600, 1000)?)?;
    std::fs::write(folder.join("highlights.png"), renderer.render_viewport(&highlighted(block)?)?)?;

    // Its ribs are 1.5 mm behind the walls and must not show.
    let (size, wall) = ([400.0, 300.0, 600.0], 1.5);
    let closed = [enclosure(size, wall), ribs(size, wall)].concat();
    std::fs::write(folder.join("enclosure.png"), renderer.render_png(&closed, &view, 800, 800)?)?;

    let half = Section { normal: [1.0, 0.0, 0.0], distance: 200.0 };
    for (name, scene) in [("enclosure", closed), ("assembly", large_assembly())] {
        let png = renderer.render_section_png(&scene, &view, Some(half), 1600, 1000)?;
        std::fs::write(folder.join(format!("{name}-cut.png")), png)?;
    }

    let components = board_with_components(12);
    for (name, eye) in [("above", [-40.0, -110.0, 130.0]), ("below", [-40.0, -110.0, -130.0])] {
        let view =
            ViewSpec::Look { eye, target: [78.0, 50.0, 0.0], up: [0.0, 0.0, 1.0], projection: Projection::Perspective };
        let png = renderer.render_png(&components, &view, 1600, 1000)?;
        std::fs::write(folder.join(format!("components-{name}.png")), png)?;
    }

    let board = large_board(0.0);
    std::fs::write(folder.join("board.png"), renderer.render_flat_png(&board, 1600, 1000)?)?;
    std::fs::write(folder.join("board-near.png"), renderer.render_flat_viewport(&near(board.clone())?)?)?;
    std::fs::write(folder.join("board-carried.png"), renderer.render_flat_viewport(&carried(board)?)?)?;
    Ok(())
}

/// A part of a board from close by. The tracks in the middle are selected, and the pointer is on what lies there.
fn near(board: FlatScene) -> Result<FlatViewport, Box<dyn Error>> {
    let mut viewport = FlatViewport::default();
    viewport.resize(1600.0, 1000.0, 1.0);
    viewport.update(board.into())?;
    viewport.zoom(12.0, 800.0, 500.0);
    let items = (0..1600).step_by(20).flat_map(|x| viewport.pick(x.into(), 500.0));
    let tracks = items.filter(|item| item.starts_with("front-tracks")).collect();
    let hover = viewport.pick(800.0, 500.0).into_iter().next();
    viewport.set_highlight(hover, tracks);
    Ok(viewport)
}

/// The same part on a grid, while the pads in the middle are carried away on lines to where they were.
fn carried(board: FlatScene) -> Result<FlatViewport, Box<dyn Error>> {
    let mut viewport = near(board)?;
    let places = (600..1000).step_by(10).flat_map(|x| (400..600).step_by(10).map(move |y| (x.into(), y.into())));
    let items = places.flat_map(|(x, y)| viewport.pick(x, y));
    let pads = items.filter(|item| item.starts_with("front-pads")).collect();
    viewport.lift(pads);
    viewport.place_preview(Pose { shift: [3.0, 2.0], degrees: 30.0, is_mirrored: true, about: [80.0, 50.0] });
    let line = |offset: f32| [80.0 + offset, 50.0, 83.0, 52.0, 0.0];
    viewport.set_guides(vec![
        Guide { color: [0, 97, 112, 255], strokes: [-1.5, -0.5, 0.5, 1.5].map(line).into() },
        Guide {
            color: [200, 52, 52, 255],
            strokes: vec![[76.0, 48.0, 78.0, 48.0, 0.2], [78.0, 48.0, 80.0, 50.0, 0.2]],
        },
    ])?;
    viewport.set_grid(Some(0.1));
    Ok(viewport)
}

/// A solid, a coloured and a translucent body with every kind of highlight.
fn highlighted(block: allsmith_mesh_data::SceneBody) -> Result<Viewport, Box<dyn Error>> {
    let mut glass = moved(body("glass", cuboid([30.0; 3])), [70.0, 5.0, 0.0]);
    glass.color = [0.2, 0.5, 0.8, 0.4];
    let mut plate = moved(body("plate", cuboid_with_hole([40.0, 40.0, 10.0], 8.0, 48)), [10.0, 50.0, 0.0]);
    plate.color = [0.8, 0.25, 0.05, 1.0];
    let mut viewport = Viewport::default();
    viewport.resize(800.0, 600.0, 1.0);
    viewport.set_scene(vec![block, glass, plate])?;
    viewport.set_standard_view(StandardView::Isometric);
    let pick = |body: &str, kind, index| Pick { body: body.to_owned(), kind, index };
    viewport.set_highlight(
        Some(pick("block", PickKind::Edge, 4)),
        vec![pick("block", PickKind::Face, 6), pick("block", PickKind::Edge, 13), pick("plate", PickKind::Face, 5)],
    );
    Ok(viewport)
}
