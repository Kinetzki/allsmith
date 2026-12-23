//! Writes pictures to look at after a change to shading or line drawing:
//! `cargo run -p allsmith-renderer --example samples -- <folder>`

use std::{error::Error, path::PathBuf};

use allsmith_renderer::{OffscreenRenderer, Pick, PickKind, Projection, StandardView, ViewSpec, Viewport};

#[path = "../tests/support/shapes.rs"]
mod shapes;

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
    Ok(())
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
