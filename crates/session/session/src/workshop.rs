//! Makes the next version of a model. Nothing here changes the open project.

use std::{collections::BTreeMap, sync::Arc};

use allsmith_board_solid::Shapes;
use allsmith_doc_model::{Command, EntityId, Feature, FeatureId, Part, PartId, Project, Sketch, SketchEdit, apply};
use allsmith_electronics_builder as electronics;
use allsmith_kernel_proto::Kernel;
use allsmith_part_library::PartSource;
use allsmith_project_store::ProjectRepository;
use allsmith_rebuilder::{BuiltPart, Edit, ImportSource, RebuildError, Rebuilder};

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
            project = apply(&project, command)?;
            match effect(command) {
                Effect::Rebuild(id, changed) => {
                    let placed = placed_by(command);
                    let edit = changed.map(|feature| Edit { feature, placed: &placed });
                    if let Some(part) = project.part(id) {
                        let previous = parts.get(&id).map(|built| &**built);
                        let rebuilt = self.rebuilder.rebuild(part, previous, edit, &|| may_go_on().is_ok());
                        if matches!(rebuilt, Err(RebuildError::Stopped)) {
                            may_go_on()?;
                        }
                        let mut built = rebuilt?;
                        if let Some(sketch) = changed {
                            project = settled(project, id, sketch, &mut built)?;
                        }
                        parts.insert(id, Arc::new(built));
                    }
                }
                Effect::Remove(id) => drop(parts.remove(&id)),
                Effect::None => {}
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

/// Stores where the solver put the sketch's points, so that the next edit starts from what the
/// user sees. Otherwise geometry jumps back to where it was drawn first.
fn settled(project: Project, id: PartId, sketch: FeatureId, built: &mut BuiltPart) -> Result<Project, SessionError> {
    let find = |project: &Project| project.part(id)?.features.iter().find(|feature| feature.id == sketch).cloned();
    let Some(edits) = find(&project).map(|drawn| built.settling_edits(&drawn)).filter(|edits| !edits.is_empty()) else {
        return Ok(project);
    };
    let project = apply(&project, &Command::EditSketch { part: id, sketch, edits }).map_err(|error| {
        tracing::warn!(%error, "a solved sketch cannot be stored");
        SessionError::new(ErrorCode::InvalidArgs, "the constraints make the sketch larger than a sketch can be")
    })?;
    if let Some(feature) = find(&project) {
        built.accept_settled(&feature);
    }
    Ok(project)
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

/// What a command means for the parts. Everything else is worked out once after all commands.
enum Effect {
    /// The feature is the one added or edited, which has to build for the change to stand.
    Rebuild(PartId, Option<FeatureId>),
    Remove(PartId),
    None,
}

fn effect(command: &Command) -> Effect {
    match command {
        Command::AddPart { id, .. } => Effect::Rebuild(*id, None),
        Command::DeletePart { part } => Effect::Remove(*part),
        Command::AddFeature { part, feature, .. } => Effect::Rebuild(*part, Some(feature.id)),
        Command::EditFeature { part, feature, .. } => Effect::Rebuild(*part, Some(*feature)),
        Command::EditSketch { part, sketch, .. } => Effect::Rebuild(*part, Some(*sketch)),
        Command::DeleteFeature { part, .. } => Effect::Rebuild(*part, None),

        Command::RenameProject { .. }
        | Command::SetUnits { .. }
        | Command::RenamePart { .. }
        | Command::ChooseForExport { .. }
        | Command::RenameFeature { .. }
        | Command::AddAssembly { .. }
        | Command::RenameAssembly { .. }
        | Command::DeleteAssembly { .. }
        | Command::AddInstance { .. }
        | Command::DeleteInstance { .. }
        | Command::PlaceInstance { .. }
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
        | Command::DeleteSimulationModel { .. } => Effect::None,
    }
}
