use allsmith_doc_model::Point2;
use allsmith_kernel_proto::ProjectedView;
use glam::DVec2;

use crate::view_plan::PaperAxis;

/// Turns view coordinates, in model millimetres, into paper coordinates.
#[derive(Debug, Clone, Copy)]
pub struct PaperMap {
    offset: DVec2,
    pub scale: f64,
}

impl PaperMap {
    pub fn point(&self, in_view: DVec2) -> DVec2 {
        self.offset + in_view * self.scale
    }

    pub fn polylines(&self, lines: &[Vec<Point2>]) -> Vec<Vec<Point2>> {
        lines.iter().map(|line| line.iter().map(|p| self.point(DVec2::from_array(*p)).to_array()).collect()).collect()
    }
}

/// Where a view sits. A view that could not be drawn still has a centre for its children.
#[derive(Debug, Clone, Copy)]
pub struct Placement {
    pub centre: DVec2,
    pub map: Option<PaperMap>,
}

/// Centres what is drawn on `position`, except along the axis shared with a parent. There the
/// view uses the parent's own mapping, so that the same model point lines up in both views
/// even when they show different amounts of the model.
pub fn place(
    position: DVec2,
    drawn: Option<&ProjectedView>,
    scale: f64,
    parent: Option<(Placement, PaperAxis)>,
) -> Placement {
    let mut centre = position;
    if let Some((parent, shared)) = parent {
        centre[shared as usize] = parent.centre[shared as usize];
    }
    let map = drawn.and_then(centre_of).map(|drawn_centre| {
        let mut offset = centre - drawn_centre * scale;
        if let Some((Placement { map: Some(parent_map), .. }, shared)) = parent {
            offset[shared as usize] = parent_map.offset[shared as usize];
        }
        PaperMap { offset, scale }
    });
    Placement { centre, map }
}

/// The middle of the bounds of everything drawn, or `None` when nothing is.
fn centre_of(view: &ProjectedView) -> Option<DVec2> {
    let lines = view.visible.iter().chain(&view.hidden).chain(view.cut_faces.iter().flatten());
    let points = lines.flatten().map(|point| DVec2::from_array(*point));
    let (min, max) = points.fold(None, |bounds: Option<(DVec2, DVec2)>, point| {
        Some(bounds.map_or((point, point), |(min, max)| (min.min(point), max.max(point))))
    })?;
    Some((min + max) / 2.0)
}
