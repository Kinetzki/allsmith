//! Carries out validated commands on a copy of the project.

mod copies;
mod electronics;
mod numbers;
mod sketch;
mod steps;
mod views;

pub(crate) use copies::copy_of;
pub(crate) use electronics::{edited_board, edited_circuit, edited_footprint, edited_symbol};
pub(crate) use numbers::{follow, with_edited_numbers, work_out};
pub use sketch::{edited_sketch, settle};
pub(crate) use steps::moved;
pub(crate) use views::with_edited_view;

use std::{collections::BTreeSet, sync::Arc};

use allsmith_electronics_model::{Circuit, ComponentId};

use crate::{
    Assembly, Command, DocError, Drawing, ExportItem, Feature, FeatureId, FeatureKind, Formulas, Instance, Joint,
    JointMotion, Material, Member, Part, PartId, Project, TitleBlock, Transform,
    formulas::{self, Results},
    lookup::{find, find_mut, member_name, position, remove},
    naming::{name_or_next, next_name, without_number},
    validate,
    validate::values::Within,
};
use electronics::renumber_pins;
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
        Command::EditNumbers { edits } => *project = with_edited_numbers(project, edits)?,

        Command::AddPart { id, name } => {
            project.parts.push(Part::new(*id, name.trim()));
        }
        Command::RenamePart { part, name } => rename(&mut find_mut(&mut project.parts, *part)?.name, name),
        Command::DeletePart { part } => drop(remove(&mut project.parts, *part)?),
        Command::DuplicatePart { part, id, name } => {
            let at = position(&project.parts, *part)?;
            let copy = copy_of(project, &project.parts[at], *id, name);
            project.parts.insert(at + 1, copy);
        }
        Command::SetPartLook { part, color, material } => {
            let part = find_mut(&mut project.parts, *part)?;
            part.color = *color;
            part.material = material.clone().map(|own| Material { name: own.name.trim().to_owned(), ..own });
        }
        Command::ChooseForExport { items, chosen } => {
            for item in items {
                let is_left_out = match item {
                    ExportItem::Part(part) => &mut find_mut(&mut project.parts, *part)?.left_out_of_export,
                    ExportItem::Board(board) => {
                        &mut Arc::make_mut(find_mut(&mut project.boards, *board)?).left_out_of_export
                    }
                };
                *is_left_out = !chosen;
            }
        }
        Command::AddFeature { part, feature, after } => {
            let feature = with_results(project, feature)?;
            add_feature(find_mut(&mut project.parts, *part)?, &feature, *after)?;
        }
        Command::EditFeature { part, feature, kind, formulas } => {
            let edited = edited_feature(project, *part, *feature, kind, formulas.as_ref())?;
            *find_mut(&mut find_mut(&mut project.parts, *part)?.features, *feature)? = edited;
        }
        Command::RenameFeature { part, feature, name } => {
            rename(&mut find_mut(&mut find_mut(&mut project.parts, *part)?.features, *feature)?.name, name);
        }
        Command::DeleteFeature { part, feature } => {
            remove(&mut find_mut(&mut project.parts, *part)?.features, *feature)?;
        }
        Command::SwitchFeature { part, feature, off } => {
            find_mut(&mut find_mut(&mut project.parts, *part)?.features, *feature)?.off = *off;
        }
        Command::MoveFeature { part, feature, before } => {
            let part = find_mut(&mut project.parts, *part)?;
            part.features = moved(&part.features, *feature, *before)?;
        }
        Command::EditSketch { part, sketch, edits } => {
            let edited = edited_sketch(project, *part, *sketch, edits)?;
            *find_mut(&mut find_mut(&mut project.parts, *part)?.features, *sketch)? = edited;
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
            let label = member_name(project, instance.member)?.to_owned();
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
        Command::ExchangePart { assembly, instance, part } => {
            let name_of = |member| member_name(project, member).map(str::to_owned);
            let old = name_of(find(&find(&project.assemblies, *assembly)?.instances, *instance)?.member);
            let new = name_of(Member::Part(*part))?;
            let instances = &mut find_mut(&mut project.assemblies, *assembly)?.instances;
            let at = position(instances, *instance)?;
            // A name such as "Screw 3" was made from that of the part, and would be wrong from now on.
            if old.is_ok_and(|old| without_number(&instances[at].name) == old) {
                instances[at].name = next_name(&new, instances.iter().map(|other| other.name.as_str()));
            }
            instances[at].member = Member::Part(*part);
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
            notes: Vec::new(),
            parts_list: false,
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
        Command::AddNote { drawing, note } => find_mut(&mut project.drawings, *drawing)?.notes.push(note.clone()),
        Command::EditNote { drawing, note } => {
            *find_mut(&mut find_mut(&mut project.drawings, *drawing)?.notes, note.id)? = note.clone();
        }
        Command::DeleteNote { drawing, note } => {
            remove(&mut find_mut(&mut project.drawings, *drawing)?.notes, *note)?;
        }
        Command::SetPartsList { drawing, shown } => {
            find_mut(&mut project.drawings, *drawing)?.parts_list = *shown;
        }

        Command::AddCircuit { circuit } => project.circuits.push(circuit.clone()),
        Command::RenameCircuit { circuit, name } => {
            rename(&mut Arc::make_mut(find_mut(&mut project.circuits, *circuit)?).name, name);
        }
        Command::DeleteCircuit { circuit } => {
            remove(&mut project.circuits, *circuit)?;
            project.boards.retain(|board| board.circuit != Some(*circuit));
        }
        Command::EditCircuit { circuit, edits } => {
            let edited = Arc::new(edited_circuit(project, *circuit, edits)?);
            let before = std::mem::replace(find_mut(&mut project.circuits, *circuit)?, Arc::clone(&edited));
            take_off_board(project, &before, &edited);
        }

        Command::AddBoard { board } => project.boards.push(board.clone()),
        Command::RenameBoard { board, name } => {
            rename(&mut Arc::make_mut(find_mut(&mut project.boards, *board)?).name, name);
        }
        Command::DeleteBoard { board } => drop(remove(&mut project.boards, *board)?),
        Command::EditBoard { board, edits } => {
            let edited = edited_board(project, *board, edits)?;
            *find_mut(&mut project.boards, *board)? = Arc::new(edited);
        }

        Command::AddSymbol { symbol } => project.symbols.push(symbol.clone()),
        Command::EditSymbol { symbol, edits } => {
            let (corrected, renumbered) = edited_symbol(project, *symbol, edits)?;
            *find_mut(&mut project.symbols, *symbol)? = Arc::new(corrected);
            renumber_pins(project, *symbol, &renumbered);
        }
        Command::DeleteSymbol { symbol } => drop(remove(&mut project.symbols, *symbol)?),
        Command::AddFootprint { footprint } => project.footprints.push(footprint.clone()),
        Command::EditFootprint { footprint, edits } => {
            let corrected = edited_footprint(project, *footprint, edits)?;
            *find_mut(&mut project.footprints, *footprint)? = Arc::new(corrected);
        }
        Command::DeleteFootprint { footprint } => drop(remove(&mut project.footprints, *footprint)?),

        Command::AddSimulationModel { simulation_model } => project.simulation_models.push(simulation_model.clone()),
        Command::RenameSimulationModel { simulation_model, name } => {
            rename(&mut Arc::make_mut(find_mut(&mut project.simulation_models, *simulation_model)?).name, name);
        }
        Command::DeleteSimulationModel { simulation_model } => {
            remove(&mut project.simulation_models, *simulation_model)?;
        }
    }
    Ok(())
}

/// Components that are gone from a circuit lose their place on its board. Their tracks stay (A129).
fn take_off_board(project: &mut Project, before: &Circuit, after: &Circuit) {
    let left: BTreeSet<ComponentId> = after.components.iter().map(|component| component.id).collect();
    let ids = before.components.iter().map(|component| component.id);
    let gone: BTreeSet<ComponentId> = ids.filter(|id| !left.contains(id)).collect();
    for board in project.boards.iter_mut().filter(|board| board.circuit == Some(after.id)) {
        if board.placements.iter().any(|placement| gone.contains(&placement.component)) {
            Arc::make_mut(board).placements.retain(|placement| !gone.contains(&placement.component));
        }
    }
}

/// A new step, with what its formulas give.
pub(crate) fn with_results(project: &Project, step: &Feature) -> Result<Feature, DocError> {
    let mut step = step.clone();
    formulas::follow(&mut step, &Results::of(&project.numbers)).within("kind")?;
    Ok(step)
}

/// The step as it will be after an edit.
pub(crate) fn edited_feature(
    project: &Project,
    part: PartId,
    step: FeatureId,
    kind: &FeatureKind,
    formulas: Option<&Formulas>,
) -> Result<Feature, DocError> {
    let step = find(&find(&project.parts, part)?.features, step)?;
    formulas::edited(step, kind, formulas, &Results::of(&project.numbers)).within("kind")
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
