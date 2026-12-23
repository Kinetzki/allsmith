//! Carries out validated commands on a copy of the project.

mod sketch;
mod views;

pub(crate) use sketch::edited_sketch;
pub(crate) use views::with_edited_view;

use crate::{
    Assembly, Command, DocError, Drawing, Feature, FeatureId, FeatureKind, Instance, Joint, JointMotion, Part, Project,
    TitleBlock, Transform,
    lookup::{find, find_mut, position, remove},
    naming::name_or_next,
    validate,
};
use views::delete_view;

/// Validates the command and returns the changed project. The input is never modified.
pub fn apply(project: &Project, command: &Command) -> Result<Project, DocError> {
    validate(project, command)?;
    let mut changed = project.clone();
    carry_out(&mut changed, command)?;
    Ok(changed)
}

fn carry_out(project: &mut Project, command: &Command) -> Result<(), DocError> {
    match command {
        Command::RenameProject { name } => rename(&mut project.name, name),
        Command::SetUnits { units } => project.units = *units,

        Command::AddPart { id, name } => {
            project.parts.push(Part { id: *id, name: name.trim().to_owned(), features: Vec::new() });
        }
        Command::RenamePart { part, name } => rename(&mut find_mut(&mut project.parts, *part)?.name, name),
        Command::DeletePart { part } => drop(remove(&mut project.parts, *part)?),
        Command::AddFeature { part, feature, after } => {
            add_feature(find_mut(&mut project.parts, *part)?, feature, *after)?;
        }
        Command::EditFeature { part, feature, kind } => {
            find_mut(&mut find_mut(&mut project.parts, *part)?.features, *feature)?.kind = kind.clone();
        }
        Command::RenameFeature { part, feature, name } => {
            rename(&mut find_mut(&mut find_mut(&mut project.parts, *part)?.features, *feature)?.name, name);
        }
        Command::DeleteFeature { part, feature } => {
            remove(&mut find_mut(&mut project.parts, *part)?.features, *feature)?;
        }
        Command::EditSketch { part, sketch, edits } => {
            let part = find_mut(&mut project.parts, *part)?;
            let edited = edited_sketch(part, *sketch, edits)?;
            find_mut(&mut part.features, *sketch)?.kind = FeatureKind::Sketch { sketch: edited };
        }

        Command::AddAssembly { id, name } => project.assemblies.push(Assembly {
            id: *id,
            name: name.trim().to_owned(),
            instances: Vec::new(),
            joints: Vec::new(),
        }),
        Command::RenameAssembly { assembly, name } => {
            rename(&mut find_mut(&mut project.assemblies, *assembly)?.name, name);
        }
        Command::DeleteAssembly { assembly } => drop(remove(&mut project.assemblies, *assembly)?),
        Command::AddInstance { assembly, instance } => {
            let label = find(&project.parts, instance.part)?.name.clone();
            add_instance(find_mut(&mut project.assemblies, *assembly)?, instance, &label);
        }
        Command::DeleteInstance { assembly, instance } => {
            let assembly = find_mut(&mut project.assemblies, *assembly)?;
            remove(&mut assembly.instances, *instance)?;
            assembly.joints.retain(|joint| joint.parent.instance != *instance && joint.child.instance != *instance);
        }
        Command::PlaceInstance { assembly, instance, placement, grounded } => {
            let instance = find_mut(&mut find_mut(&mut project.assemblies, *assembly)?.instances, *instance)?;
            instance.placement = normalized(placement);
            instance.grounded = *grounded;
        }
        Command::AddJoint { assembly, joint } => {
            let assembly = find_mut(&mut project.assemblies, *assembly)?;
            let joint = named_joint(assembly, joint);
            assembly.joints.push(joint);
        }
        Command::EditJoint { assembly, joint } => {
            let assembly = find_mut(&mut project.assemblies, *assembly)?;
            let replacement = named_joint(assembly, joint);
            *find_mut(&mut assembly.joints, joint.id)? = replacement;
        }
        Command::DeleteJoint { assembly, joint } => {
            remove(&mut find_mut(&mut project.assemblies, *assembly)?.joints, *joint)?;
        }

        Command::AddDrawing { id, name, sheet } => project.drawings.push(Drawing {
            id: *id,
            name: name.trim().to_owned(),
            sheet: *sheet,
            title_block: TitleBlock::default(),
            views: Vec::new(),
            dimensions: Vec::new(),
        }),
        Command::RenameDrawing { drawing, name } => {
            rename(&mut find_mut(&mut project.drawings, *drawing)?.name, name);
        }
        Command::DeleteDrawing { drawing } => drop(remove(&mut project.drawings, *drawing)?),
        Command::SetSheet { drawing, sheet } => find_mut(&mut project.drawings, *drawing)?.sheet = *sheet,
        Command::SetTitleBlock { drawing, title_block } => {
            find_mut(&mut project.drawings, *drawing)?.title_block = title_block.clone();
        }
        Command::AddView { drawing, view } => find_mut(&mut project.drawings, *drawing)?.views.push(view.clone()),
        Command::EditView { drawing, view } => {
            let drawing = find_mut(&mut project.drawings, *drawing)?;
            drawing.views = with_edited_view(drawing, view)?;
        }
        Command::DeleteView { drawing, view } => delete_view(find_mut(&mut project.drawings, *drawing)?, *view),
        Command::AddDimension { drawing, dimension } => {
            find_mut(&mut project.drawings, *drawing)?.dimensions.push(dimension.clone());
        }
        Command::EditDimension { drawing, dimension } => {
            let drawing = find_mut(&mut project.drawings, *drawing)?;
            *find_mut(&mut drawing.dimensions, dimension.id)? = dimension.clone();
        }
        Command::DeleteDimension { drawing, dimension } => {
            remove(&mut find_mut(&mut project.drawings, *drawing)?.dimensions, *dimension)?;
        }
    }
    Ok(())
}

fn rename(name: &mut String, new: &str) {
    *name = new.trim().to_owned();
}

fn add_feature(part: &mut Part, feature: &Feature, after: Option<FeatureId>) -> Result<(), DocError> {
    let at = after.map_or(Ok(part.features.len()), |id| position(&part.features, id).map(|index| index + 1))?;
    let names = part.features.iter().map(|feature| feature.name.as_str());
    let name = name_or_next(&feature.name, feature.kind.label(), names);
    part.features.insert(at, Feature { name, ..feature.clone() });
    Ok(())
}

fn add_instance(assembly: &mut Assembly, instance: &Instance, label: &str) {
    let name = name_or_next(&instance.name, label, assembly.instances.iter().map(|other| other.name.as_str()));
    assembly.instances.push(Instance { name, placement: normalized(&instance.placement), ..instance.clone() });
}

fn named_joint(assembly: &Assembly, joint: &Joint) -> Joint {
    let label = match joint.motion {
        JointMotion::Rigid => "Rigid",
        JointMotion::Revolute { .. } => "Revolute",
        JointMotion::Slider { .. } => "Slider",
        JointMotion::Cylindrical { .. } => "Cylindrical",
        JointMotion::Planar { .. } => "Planar",
    };
    let others = assembly.joints.iter().filter(|other| other.id != joint.id).map(|other| other.name.as_str());
    Joint { name: name_or_next(&joint.name, label, others), ..joint.clone() }
}

fn normalized(transform: &Transform) -> Transform {
    let norm = transform.rotation.iter().map(|value| value * value).sum::<f64>().sqrt();
    if (norm - 1.0).abs() < 1e-15 {
        return *transform;
    }
    Transform { translation: transform.translation, rotation: transform.rotation.map(|value| value / norm) }
}
