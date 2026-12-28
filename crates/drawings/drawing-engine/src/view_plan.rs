use std::collections::HashMap;

use allsmith_doc_model::{DrawingView, ModelRef, ProjectionAngle, ViewId, ViewKind, ViewSide};
use allsmith_kernel_proto::SectionPlane;
use glam::DVec3;

use crate::view_frame::ViewFrame;

/// What a view shows, once its chain of parents is followed.
#[derive(Debug, Clone)]
pub struct ViewPlan {
    pub model: ModelRef,
    /// How far an assembly is pulled apart, from 0 to 1.
    pub exploded: f64,
    pub frame: ViewFrame,
    pub section: Option<SectionPlane>,
    pub aligned: Option<Alignment>,
}

/// A projected view takes one paper coordinate from its parent.
#[derive(Debug, Clone, Copy)]
pub struct Alignment {
    /// Index of the parent in the drawing's views.
    pub parent: usize,
    pub shared: PaperAxis,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaperAxis {
    X = 0,
    Y = 1,
}

pub struct ViewPlans {
    /// In the order of the drawing's views, each with the reason if it cannot be planned.
    pub plans: Vec<Result<ViewPlan, String>>,
    /// Every index once, parents before their children.
    pub parents_first: Vec<usize>,
}

pub fn plan_views(views: &[DrawingView], angle: ProjectionAngle) -> ViewPlans {
    let mut index_of: HashMap<ViewId, usize> = HashMap::new();
    for (index, view) in views.iter().enumerate() {
        index_of.entry(view.id).or_insert(index);
    }
    let parent_of = |index: usize| parent_id(&views[index].kind).and_then(|id| index_of.get(&id).copied());

    let mut plans: Vec<Option<Result<ViewPlan, String>>> = vec![None; views.len()];
    let mut climbed = vec![false; views.len()];
    let mut parents_first = Vec::with_capacity(views.len());
    for start in 0..views.len() {
        let mut chain = Vec::new();
        let mut next = Some(start);
        let mut is_loop = false;
        while let Some(index) = next.filter(|index| plans[*index].is_none()) {
            if climbed[index] {
                is_loop = true;
                break;
            }
            climbed[index] = true;
            chain.push(index);
            next = parent_of(index);
        }
        for index in chain.into_iter().rev() {
            let parent = parent_of(index).and_then(|parent| Some((parent, plans[parent].as_ref()?)));
            let plan = if is_loop {
                Err("its parent views form a loop".to_owned())
            } else {
                plan_view(&views[index].kind, parent, angle)
            };
            plans[index] = Some(plan);
            parents_first.push(index);
        }
    }
    ViewPlans { plans: plans.into_iter().flatten().collect(), parents_first }
}

pub fn parent_id(kind: &ViewKind) -> Option<ViewId> {
    match kind {
        ViewKind::Base { .. } => None,
        ViewKind::Projected { parent, .. } | ViewKind::Section { parent, .. } => Some(*parent),
    }
}

fn plan_view(
    kind: &ViewKind,
    parent: Option<(usize, &Result<ViewPlan, String>)>,
    angle: ProjectionAngle,
) -> Result<ViewPlan, String> {
    match kind {
        ViewKind::Base { model, direction, exploded } => Ok(ViewPlan {
            model: *model,
            exploded: *exploded,
            frame: ViewFrame::looking(*direction),
            section: None,
            aligned: None,
        }),
        ViewKind::Projected { side, .. } => {
            let (parent_index, parent) = usable(parent)?;
            let shared = match side {
                ViewSide::Left | ViewSide::Right => PaperAxis::Y,
                ViewSide::Above | ViewSide::Below => PaperAxis::X,
            };
            Ok(ViewPlan {
                model: parent.model,
                exploded: parent.exploded,
                frame: parent.frame.beside(*side, angle),
                section: None,
                aligned: Some(Alignment { parent: parent_index, shared }),
            })
        }
        ViewKind::Section { origin, normal, .. } => {
            let (_, parent) = usable(parent)?;
            if !DVec3::from_array(*origin).is_finite() {
                return Err("the section plane has no valid origin".to_owned());
            }
            let frame =
                parent.frame.facing(DVec3::from_array(*normal)).ok_or("the section plane has no valid normal")?;
            let section = SectionPlane { origin: *origin, normal: frame.toward_viewer.to_array() };
            let (model, exploded) = (parent.model, parent.exploded);
            Ok(ViewPlan { model, exploded, frame, section: Some(section), aligned: None })
        }
    }
}

fn usable(parent: Option<(usize, &Result<ViewPlan, String>)>) -> Result<(usize, &ViewPlan), String> {
    match parent {
        Some((index, Ok(plan))) => Ok((index, plan)),
        Some((_, Err(_))) => Err("its parent view cannot be placed".to_owned()),
        None => Err("its parent view does not exist".to_owned()),
    }
}
