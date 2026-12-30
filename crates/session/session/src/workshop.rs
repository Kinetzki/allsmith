//! Makes the next version of a model. Nothing here changes the open project.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use allsmith_board_solid::Shapes;
use allsmith_doc_model::{
    Command, EntityId, Feature, FeatureId, FeatureKind, Part, PartId, Project, Sketch, SketchEdit, apply,
};
use allsmith_electronics_builder as electronics;
use allsmith_kernel_proto::Kernel;
use allsmith_part_library::PartSource;
use allsmith_project_store::ProjectRepository;
use allsmith_rebuilder::{BuiltPart, Edit, FeatureStatus, ImportSource, RebuildError, Rebuilder};

use crate::{
    ErrorCode, SessionError, assemblies,
    boards_in_space::BoardsInSpace,
    exploded::LastWays,
    listeners::Listeners,
    model::{Built, Model},
    shape_files::ProjectShapes,
    shape_loader::ShapeLoader,
    simulation_models::check_new_model,
    solids::solids,
    view_cache::ViewCache,
};

/// Asked between the steps of a long change whether to go on.
pub(crate) type MayGoOn<'a> = &'a dyn Fn() -> Result<(), SessionError>;

pub(crate) struct Workshop {
    pub kernel: Arc<dyn Kernel>,
    pub rebuilder: Rebuilder,
    pub views: ViewCache,
    pub ways: LastWays,
    pub in_space: BoardsInSpace,
    pub loader: ShapeLoader,
}

struct StoredImports(Arc<dyn ProjectRepository>);

impl ImportSource for StoredImports {
    fn read(&self, file: &str) -> Result<Vec<u8>, String> {
        self.0.read_import(file).map_err(|error| {
            tracing::warn!(%error, "an imported file cannot be read");
            error.to_string()
        })
    }
}

impl Workshop {
    pub fn new(
        kernel: Arc<dyn Kernel>,
        repository: Arc<dyn ProjectRepository>,
        library: Arc<dyn PartSource>,
        listeners: Arc<Listeners>,
    ) -> Self {
        let rebuilder = Rebuilder::new(Arc::clone(&kernel), Arc::new(StoredImports(Arc::clone(&repository))));
        let shapes = Shapes::new(Arc::clone(&kernel), Arc::new(ProjectShapes { repository, library }));
        let loader = ShapeLoader::new(shapes, listeners);
        let (views, ways, in_space) = Default::default();
        Self { kernel, rebuilder, views, ways, in_space, loader }
    }

    /// Applies the commands in order. Any that is refused refuses them all.
    pub fn change(&self, before: &Model, commands: &[Command], may_go_on: MayGoOn<'_>) -> Result<Model, SessionError> {
        let mut project = Project::clone(&before.project);
        let mut parts = before.built.parts.clone();
        for command in commands {
            may_go_on()?;
            check_new_model(command)?;
            let next = apply(&project, command)?;
            let earlier = std::mem::replace(&mut project, next);
            let placed = placed_by(command);
            for (id, changed) in rebuilds(command, &earlier, &project, &parts) {
                let Some(part) = project.part(id) else {
                    parts.remove(&id);
                    continue;
                };
                let edit =
                    |step: &ChangedStep| Edit { feature: step.id, placed: &placed, has_to_build: step.has_to_build };
                let edits: Vec<Edit<'_>> = changed.iter().map(edit).collect();
                let previous = parts.get(&id).map(|built| &**built);
                let rebuilt = self.rebuilder.rebuild(part, previous, &edits, &|| may_go_on().is_ok());
                if matches!(rebuilt, Err(RebuildError::Stopped)) {
                    may_go_on()?;
                }
                let mut built = rebuilt?;
                let followers = part.features.iter().filter(|step| follows_edges(step)).map(|step| step.id);
                let solved: BTreeSet<_> = changed.iter().map(|step| step.id).chain(followers).collect();
                solved.into_iter().try_for_each(|sketch| settle(&mut project, id, sketch, &mut built))?;
                parts.insert(id, Arc::new(built));
            }
        }
        let solve = |part: PartId, sketch: &Feature| solved(&parts, part, sketch);
        let electronics = electronics::follow_and_update(&mut project, &before.built.electronics, &solve)?;
        let solids = solids(&project, &electronics, self.loader.shapes(), &before.built.solids);
        let mut built = Built { parts, electronics, solids, assemblies: BTreeMap::new() };
        built.assemblies = assemblies::solve_changed(&project, &built, before)?;
        Ok(Model { project: Arc::new(project), built })
    }

    /// Builds everything in a document, taking what fits from `held`.
    pub fn build(&self, project: Arc<Project>, held: &Built) -> Result<Model, SessionError> {
        let previous = |part: &Part| held.parts.get(&part.id).map(|built| &**built);
        let built = self.rebuilder.rebuild_all(project.parts.iter().map(|part| (part, previous(part))))?;
        let ids = project.parts.iter().map(|part| part.id);
        let parts: BTreeMap<_, _> = ids.zip(built.into_iter().map(Arc::new)).collect();
        let solve = |part: PartId, sketch: &Feature| solved(&parts, part, sketch);
        let electronics = electronics::update(&project, &held.electronics, &solve);
        let solids = solids(&project, &electronics, self.loader.shapes(), &held.solids);
        let mut built = Built { parts, electronics, solids, assemblies: BTreeMap::new() };
        built.assemblies = assemblies::solve_all(&project, &built);
        Ok(Model { project, built })
    }

    /// The same version with the 3D shapes that were loaded since it was made. Nothing else can differ.
    pub fn with_loaded_shapes(&self, model: &Model) -> Model {
        let Built { electronics, solids: known, .. } = &model.built;
        let solids = solids(&model.project, electronics, self.loader.shapes(), known);
        Model { project: Arc::clone(&model.project), built: Built { solids, ..model.built.clone() } }
    }
}

/// The sketch as its constraints hold it, for the boards that follow it (D50).
fn solved(parts: &BTreeMap<PartId, Arc<BuiltPart>>, part: PartId, sketch: &Feature) -> Result<Sketch, String> {
    parts.get(&part).ok_or("its part was not built")?.solved_sketch(sketch)
}

fn follows_edges(step: &Feature) -> bool {
    matches!(&step.kind, FeatureKind::Sketch { sketch } if sketch.followers().next().is_some())
}

/// Stores where the solver and the edges that it follows put the sketch's points, so that the next edit starts from
/// what the user sees. Otherwise geometry jumps back to where it was drawn first.
fn settle(project: &mut Project, part: PartId, sketch: FeatureId, built: &mut BuiltPart) -> Result<(), SessionError> {
    let (Some(points), Some(radii)) = (built.sketch_points.get(&sketch), built.sketch_radii.get(&sketch)) else {
        return Ok(());
    };
    let has_moved = allsmith_doc_model::settle(project, part, sketch, points, radii).map_err(|error| {
        tracing::warn!(%error, "a solved sketch cannot be stored");
        SessionError::new(ErrorCode::InvalidArgs, "the constraints make the sketch larger than a sketch can be")
    })?;
    let step = project.part(part).and_then(|part| part.features.iter().find(|step| step.id == sketch));
    if let Some(step) = step.filter(|_| has_moved) {
        built.accept_settled(step);
    }
    Ok(())
}

/// The points and circles that a command puts somewhere.
pub(crate) fn placed_by(command: &Command) -> Vec<EntityId> {
    let Command::EditSketch { edits, .. } = command else { return Vec::new() };
    let placed = edits.iter().filter_map(|edit| match edit {
        SketchEdit::MovePoint { point, .. } => Some(*point),
        SketchEdit::SetCircleRadius { circle, .. } => Some(*circle),
        _ => None,
    });
    placed.collect()
}

/// A step that a command adds or edits, or that has another number after it.
struct ChangedStep {
    id: FeatureId,
    /// Whether the command is refused if the step cannot be built.
    has_to_build: bool,
}

/// The parts to build again after a command, or to forget when they are gone, each with its changed steps. Everything
/// else is worked out once after all commands.
fn rebuilds(
    command: &Command,
    before: &Project,
    after: &Project,
    built: &BTreeMap<PartId, Arc<BuiltPart>>,
) -> Vec<(PartId, Vec<ChangedStep>)> {
    let with = |part: &PartId, id: &FeatureId| vec![(*part, vec![ChangedStep { id: *id, has_to_build: true }])];
    match command {
        Command::AddPart { id: part, .. }
        | Command::DuplicatePart { id: part, .. }
        | Command::DeletePart { part }
        | Command::DeleteFeature { part, .. } => vec![(*part, Vec::new())],
        Command::SwitchFeature { part, feature, .. } => vec![(*part, off_with(built, *part, *feature))],
        Command::MoveFeature { part, feature, .. } => {
            vec![(*part, vec![ChangedStep { id: *feature, has_to_build: was_built(built, *part, *feature) }])]
        }
        Command::AddFeature { part, feature, .. } => with(part, &feature.id),
        Command::EditFeature { part, feature, .. } => with(part, feature),
        Command::EditSketch { part, sketch, .. } => with(part, sketch),
        Command::EditNumbers { .. } => following(before, after, built),

        Command::RenameProject { .. }
        | Command::SetUnits { .. }
        | Command::RenamePart { .. }
        | Command::SetPartLook { .. }
        | Command::ChooseForExport { .. }
        | Command::RenameFeature { .. }
        | Command::AddAssembly { .. }
        | Command::RenameAssembly { .. }
        | Command::DeleteAssembly { .. }
        | Command::AddInstance { .. }
        | Command::DeleteInstance { .. }
        | Command::PlaceInstance { .. }
        | Command::ExchangePart { .. }
        | Command::AddJoint { .. }
        | Command::EditJoint { .. }
        | Command::DeleteJoint { .. }
        | Command::AddDrawing { .. }
        | Command::RenameDrawing { .. }
        | Command::DeleteDrawing { .. }
        | Command::SetSheet { .. }
        | Command::SetTitleBlock { .. }
        | Command::AddView { .. }
        | Command::EditView { .. }
        | Command::DeleteView { .. }
        | Command::AddDimension { .. }
        | Command::EditDimension { .. }
        | Command::DeleteDimension { .. }
        | Command::AddNote { .. }
        | Command::EditNote { .. }
        | Command::DeleteNote { .. }
        | Command::SetPartsList { .. }
        | Command::AddCircuit { .. }
        | Command::RenameCircuit { .. }
        | Command::DeleteCircuit { .. }
        | Command::EditCircuit { .. }
        | Command::AddBoard { .. }
        | Command::RenameBoard { .. }
        | Command::DeleteBoard { .. }
        | Command::EditBoard { .. }
        | Command::AddSymbol { .. }
        | Command::EditSymbol { .. }
        | Command::DeleteSymbol { .. }
        | Command::AddFootprint { .. }
        | Command::EditFootprint { .. }
        | Command::DeleteFootprint { .. }
        | Command::AddSimulationModel { .. }
        | Command::RenameSimulationModel { .. }
        | Command::DeleteSimulationModel { .. } => Vec::new(),
    }
}

/// The parts with steps that follow a named number and got another one. A step that was broken before cannot have the
/// change refused (A709).
fn following(
    before: &Project,
    after: &Project,
    built: &BTreeMap<PartId, Arc<BuiltPart>>,
) -> Vec<(PartId, Vec<ChangedStep>)> {
    let parts = before.parts.iter().zip(&after.parts).map(|(old, new)| {
        let steps = old.features.iter().zip(&new.features).filter(|(old, new)| !old.builds_like(new));
        let changed = |step: &Feature| ChangedStep { id: step.id, has_to_build: was_built(built, new.id, step.id) };
        let steps = steps.map(|(_, step)| changed(step));
        (new.id, steps.collect::<Vec<_>>())
    });
    parts.filter(|(_, steps)| !steps.is_empty()).collect()
}

fn was_built(built: &BTreeMap<PartId, Arc<BuiltPart>>, part: PartId, step: FeatureId) -> bool {
    built.get(&part).is_some_and(|part| matches!(part.statuses.get(&step), Some(FeatureStatus::Ok { .. })))
}

/// The steps that are off because of this one. Switching it on brings all of them back, and flags those that cannot be
/// built, so that nobody has to repair them first (A842).
fn off_with(built: &BTreeMap<PartId, Arc<BuiltPart>>, part: PartId, step: FeatureId) -> Vec<ChangedStep> {
    let statuses = built.get(&part).into_iter().flat_map(|part| &part.statuses);
    let off = statuses.filter(|(_, status)| **status == FeatureStatus::Off { because_of: step });
    off.map(|(id, _)| ChangedStep { id: *id, has_to_build: false }).collect()
}
