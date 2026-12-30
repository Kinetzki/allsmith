//! What hangs on a view: it moves along with the view and goes when the view is deleted.

use crate::{
    DocError, Drawing, DrawingView, Point2, ViewId, ViewKind, ViewSide,
    lookup::{find, find_mut},
    validate::values::point,
};

/// The drawing's views once `view` has replaced the one with its id. Views projected from it keep their distance to
/// it. Sections are placed freely and stay where they are.
pub(crate) fn with_edited_view(drawing: &Drawing, view: &DrawingView) -> Result<Vec<DrawingView>, DocError> {
    let mut views = drawing.views.clone();
    *find_mut(&mut views, view.id)? = view.clone();

    let [from, to] = [centre(&drawing.views, view.id)?, centre(&views, view.id)?];
    let shift = [to[0] - from[0], to[1] - from[1]];
    if shift != [0.0; 2] {
        for id in descendants(&views, view.id, |kind| matches!(kind, ViewKind::Projected { .. })) {
            let follower = find_mut(&mut views, id)?;
            let [x, y] = follower.position;
            follower.position = [x + shift[0], y + shift[1]];
            point("view.position", &follower.position)?;
        }
    }
    Ok(views)
}

pub(crate) fn delete_view(drawing: &mut Drawing, view: ViewId) {
    let mut doomed = descendants(&drawing.views, view, |_| true);
    doomed.push(view);
    drawing.views.retain(|view| !doomed.contains(&view.id));
    drawing.dimensions.retain(|dimension| !doomed.contains(&dimension.view));
    drawing.notes.retain(|note| note.view.is_none_or(|view| !doomed.contains(&view)));
}

/// Where a view lies on the sheet. A projected one shares a coordinate with its parent, whatever its own position
/// says there.
fn centre(views: &[DrawingView], id: ViewId) -> Result<Point2, DocError> {
    let view = find(views, id)?;
    let mut centre = view.position;
    if let Some((_, shared)) = alignment(&view.kind) {
        let mut leader = view;
        for _ in 0..views.len() {
            let Some((parent, _)) = alignment(&leader.kind).filter(|(_, axis)| *axis == shared) else { break };
            leader = find(views, parent)?;
        }
        centre[shared] = leader.position[shared];
    }
    Ok(centre)
}

/// The parent of a projected view and the axis on which both have the same position.
fn alignment(kind: &ViewKind) -> Option<(ViewId, usize)> {
    match kind {
        ViewKind::Projected { parent, side: ViewSide::Above | ViewSide::Below } => Some((*parent, 0)),
        ViewKind::Projected { parent, side: ViewSide::Left | ViewSide::Right } => Some((*parent, 1)),
        ViewKind::Base { .. } | ViewKind::Section { .. } => None,
    }
}

/// The views that come from `view`, directly or through one another, as long as `hangs_on` accepts them.
fn descendants(views: &[DrawingView], view: ViewId, hangs_on: impl Fn(&ViewKind) -> bool) -> Vec<ViewId> {
    let mut found = Vec::new();
    let mut parent = view;
    let mut next = 0;
    loop {
        let children = views.iter().filter(|child| parent_of(child) == Some(parent) && hangs_on(&child.kind));
        found.extend(children.map(|child| child.id));
        let Some(id) = found.get(next) else { return found };
        parent = *id;
        next += 1;
    }
}

fn parent_of(view: &DrawingView) -> Option<ViewId> {
    match &view.kind {
        ViewKind::Base { .. } => None,
        ViewKind::Projected { parent, .. } | ViewKind::Section { parent, .. } => Some(*parent),
    }
}
