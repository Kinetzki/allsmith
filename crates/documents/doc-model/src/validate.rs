//! Checks commands before they are applied, and whole documents after loading.

mod assembly;
mod drawing;
pub(crate) mod electronics;
pub(crate) mod feature;
mod links;
pub(crate) mod numbers;
pub(crate) mod project;
pub(crate) mod sketch;
pub(crate) mod values;

pub(crate) use links::{Links, Scope};
use values::{Check, Within, ensure, invalid, name, optional_name, transform, unused_id};

use crate::{
    Assembly, Command, DocError, Drawing, ExportItem, Feature, FeatureId, FeatureKind, Member, Part, Project,
    apply::{
        copy_of, edited_board, edited_circuit, edited_feature, edited_footprint, edited_sketch, edited_symbol, moved,
        with_edited_numbers, with_edited_view, with_results,
    },
    lookup::{find, position},
};

/// Checks a command against the project without changing anything.
pub fn validate(project: &Project, command: &Command) -> Result<(), DocError> {
    let part = |id| find(&project.parts, id);
    let assembly = |id| find(&project.assemblies, id);
    let drawing = |id| find(&project.drawings, id);
    let circuit = |id| find(&project.circuits, id);
    let board = |id| find(&project.boards, id);
    let simulation_model = |id| find(&project.simulation_models, id);
    match command {
        Command::RenameProject { name: new } => name("name", new),
        Command::SetUnits { units: _ } => Ok(()),
        Command::EditNumbers { edits } => with_edited_numbers(project, edits).map(drop),

        Command::AddPart { id, name: new } => {
            unused_id("id", &project.parts, *id)?;
            name("name", new)
        }
        Command::RenamePart { part: id, name: new } => {
            part(*id)?;
            name("name", new)
        }
        Command::DeletePart { part: id } => part(*id).map(drop),
        Command::DuplicatePart { part: id, id: copy, name: given } => {
            unused_id("id", &project.parts, *copy)?;
            optional_name("name", given)?;
            project::part(&copy_of(project, part(*id)?, *copy, given))
        }
        Command::SetPartLook { part: id, color: _, material } => {
            part(*id)?;
            material.as_ref().map_or(Ok(()), values::material).within("material")
        }
        Command::ChooseForExport { items, chosen: _ } => {
            ensure(!items.is_empty(), "items", "must not be empty")?;
            items.iter().try_for_each(|item| match item {
                ExportItem::Part(id) => part(*id).map(drop),
                ExportItem::Board(id) => board(*id).map(drop),
            })
        }
        Command::AddFeature { part: id, feature, after } => {
            let part = part(*id)?;
            with_results(project, feature).and_then(|feature| new_feature(part, &feature, *after)).within("feature")
        }
        Command::EditFeature { part: id, feature, kind, formulas } => {
            let edited = edited_feature(project, *id, *feature, kind, formulas.as_ref())?;
            replaced_kind(part(*id)?, *feature, &edited.kind).within("kind")
        }
        Command::RenameFeature { part: id, feature, name: new } => {
            find(&part(*id)?.features, *feature)?;
            name("name", new)
        }
        Command::DeleteFeature { part: id, feature } | Command::SwitchFeature { part: id, feature, off: _ } => {
            find(&part(*id)?.features, *feature).map(drop)
        }
        Command::MoveFeature { part: id, feature, before } => moved(&part(*id)?.features, *feature, *before).map(drop),
        Command::EditSketch { part: id, sketch, edits } => edited_sketch(project, *id, *sketch, edits).map(drop),

        Command::AddAssembly { id, name: new } => {
            unused_id("id", &project.assemblies, *id)?;
            name("name", new)
        }
        Command::RenameAssembly { assembly: id, name: new } => {
            assembly(*id)?;
            name("name", new)
        }
        Command::DeleteAssembly { assembly: id } => assembly(*id).map(drop),
        Command::AddInstance { assembly: id, instance } => {
            unused_id("instance.id", &assembly(*id)?.instances, instance.id)?;
            assembly::instance(project, instance, Links::Live).within("instance")
        }
        Command::DeleteInstance { assembly: id, instance } => find(&assembly(*id)?.instances, *instance).map(drop),
        Command::PlaceInstance { assembly: id, instance, placement, grounded: _ } => {
            find(&assembly(*id)?.instances, *instance)?;
            transform("placement", placement)
        }
        Command::ExchangePart { assembly: id, instance, part: new } => {
            let Member::Part(old) = find(&assembly(*id)?.instances, *instance)?.member else {
                return Err(invalid("instance", "shows a board, and only a part can be exchanged"));
            };
            part(*new)?;
            ensure(old != *new, "part", "is the one that is there already")
        }
        Command::AddJoint { assembly: id, joint } => {
            let assembly: &Assembly = assembly(*id)?;
            unused_id("joint.id", &assembly.joints, joint.id)?;
            assembly::joint(project, assembly, joint, Links::Live).within("joint")
        }
        Command::EditJoint { assembly: id, joint } => {
            let assembly: &Assembly = assembly(*id)?;
            let current = find(&assembly.joints, joint.id)?;
            let links = links_of_edit((&current.parent, &current.child) == (&joint.parent, &joint.child));
            assembly::joint(project, assembly, joint, links).within("joint")
        }
        Command::DeleteJoint { assembly: id, joint } => find(&assembly(*id)?.joints, *joint).map(drop),

        Command::AddDrawing { id, name: new, sheet } => {
            unused_id("id", &project.drawings, *id)?;
            name("name", new)?;
            drawing::sheet(sheet).within("sheet")
        }
        Command::RenameDrawing { drawing: id, name: new } => {
            drawing(*id)?;
            name("name", new)
        }
        Command::DeleteDrawing { drawing: id } => drawing(*id).map(drop),
        Command::SetSheet { drawing: id, sheet } => {
            drawing(*id)?;
            drawing::sheet(sheet).within("sheet")
        }
        Command::SetTitleBlock { drawing: id, title_block } => {
            drawing(*id)?;
            drawing::title_block(title_block).within("title_block")
        }
        Command::AddView { drawing: id, view } => {
            let drawing: &Drawing = drawing(*id)?;
            unused_id("view.id", &drawing.views, view.id)?;
            drawing::view(project, drawing, view, Links::Live).within("view")
        }
        Command::EditView { drawing: id, view } => {
            let drawing: &Drawing = drawing(*id)?;
            let links = links_of_edit(find(&drawing.views, view.id)?.kind == view.kind);
            drawing::view(project, drawing, view, links).within("view")?;
            with_edited_view(drawing, view).map(drop)
        }
        Command::DeleteView { drawing: id, view } => find(&drawing(*id)?.views, *view).map(drop),
        Command::AddDimension { drawing: id, dimension } => {
            let drawing: &Drawing = drawing(*id)?;
            unused_id("dimension.id", &drawing.dimensions, dimension.id)?;
            drawing::dimension(project, drawing, dimension, Links::Live).within("dimension")
        }
        Command::EditDimension { drawing: id, dimension } => {
            let drawing: &Drawing = drawing(*id)?;
            let current = find(&drawing.dimensions, dimension.id)?;
            let links = links_of_edit((current.view, &current.kind) == (dimension.view, &dimension.kind));
            drawing::dimension(project, drawing, dimension, links).within("dimension")
        }
        Command::DeleteDimension { drawing: id, dimension } => find(&drawing(*id)?.dimensions, *dimension).map(drop),
        Command::AddNote { drawing: id, note } => {
            let drawing: &Drawing = drawing(*id)?;
            unused_id("note.id", &drawing.notes, note.id)?;
            drawing::note(project, drawing, note, Links::Live).within("note")
        }
        Command::EditNote { drawing: id, note } => {
            let drawing: &Drawing = drawing(*id)?;
            let current = find(&drawing.notes, note.id)?;
            let links = links_of_edit((current.view, &current.on) == (note.view, &note.on));
            drawing::note(project, drawing, note, links).within("note")
        }
        Command::DeleteNote { drawing: id, note } => find(&drawing(*id)?.notes, *note).map(drop),
        Command::SetPartsList { drawing: id, shown: _ } => drawing(*id).map(drop),

        Command::AddCircuit { circuit } => electronics::new_circuit(project, circuit).within("circuit"),
        Command::RenameCircuit { circuit: id, name: new } => {
            circuit(*id)?;
            name("name", new)
        }
        Command::DeleteCircuit { circuit: id } => circuit(*id).map(drop),
        Command::EditCircuit { circuit: id, edits } => edited_circuit(project, *id, edits).map(drop),

        Command::AddBoard { board } => electronics::new_board(project, board).within("board"),
        Command::RenameBoard { board: id, name: new } => {
            board(*id)?;
            name("name", new)
        }
        Command::DeleteBoard { board: id } => board(*id).map(drop),
        Command::EditBoard { board: id, edits } => edited_board(project, *id, edits).map(drop),

        Command::AddSymbol { symbol } => electronics::new_symbol(project, symbol).within("symbol"),
        Command::EditSymbol { symbol, edits } => edited_symbol(project, *symbol, edits).map(drop),
        Command::DeleteSymbol { symbol } => electronics::unused_symbol(project, *symbol),
        Command::AddFootprint { footprint } => electronics::new_footprint(project, footprint).within("footprint"),
        Command::EditFootprint { footprint, edits } => edited_footprint(project, *footprint, edits).map(drop),
        Command::DeleteFootprint { footprint } => electronics::unused_footprint(project, *footprint),

        Command::AddSimulationModel { simulation_model: model } => {
            electronics::new_simulation_model(project, model).within("simulation_model")
        }
        Command::RenameSimulationModel { simulation_model: id, name: new } => {
            simulation_model(*id)?;
            name("name", new)
        }
        Command::DeleteSimulationModel { simulation_model: id } => electronics::unused_simulation_model(project, *id),
    }
}

/// Something that lost what it refers to can still be moved and renamed, as long as the edit
/// leaves the references as they are.
fn links_of_edit(keeps_references: bool) -> Links {
    if keeps_references { Links::MayBeBroken } else { Links::Live }
}

fn new_feature(part: &Part, feature: &Feature, after: Option<FeatureId>) -> Check {
    let at = after.map_or(Ok(part.features.len()), |id| position(&part.features, id).map(|index| index + 1))?;
    unused_id("id", &part.features, feature.id)?;
    // Reusing a deleted id would make the features that still name it point forward.
    let wanted_earlier = part.features[..at].iter().any(|earlier| earlier.kind.references().contains(&feature.id));
    ensure(!wanted_earlier, "id", "belonged to a deleted feature that earlier features still use")?;
    optional_name("name", &feature.name)?;
    feature::feature(Scope { features: &part.features, at, links: Links::Live }, feature)
}

fn replaced_kind(part: &Part, id: FeatureId, kind: &FeatureKind) -> Check {
    let at = position(&part.features, id)?;
    let current = &part.features[at].kind;
    if std::mem::discriminant(current) != std::mem::discriminant(kind) {
        return Err(invalid("type", format!("must stay {:?}", current.label())));
    }
    // Sending a step again unchanged is how a crash or timeout is tried once more.
    let is_import = matches!(kind, FeatureKind::Imported { .. });
    ensure(!is_import || current == kind, "type", "imported geometry cannot be edited")?;
    feature::kind(Scope { features: &part.features, at, links: Links::Live }, kind)
}
