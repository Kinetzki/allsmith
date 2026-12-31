//! Files in and out: STEP import, model and drawing export.

use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
};

use allsmith_doc_model::{
    AssemblyId, Command, ExportItem, Feature, FeatureKind, Member, ModelRef, Part, PartId, Project, Transform,
    name_from,
};
use allsmith_kernel_proto::{
    ColoredState, ExchangeFormat, Kernel, KernelError, KernelRequest, KernelResponse, PlacedState,
};
use allsmith_kicad_format::LeftOut;
use allsmith_project_store::{ExportScope, FolderFiles, StoredImport};
use serde_json::{Value, json};

use crate::{
    Actor, BoxedComponent, ChangeOutcome, CopperToOrder, ErrorCode, ExportFormat, ExportRequest, ExportTarget,
    Exported, ProjectView, Session, SessionError, SwitchedOff, TooFine,
    bodies::{AssemblyBodies, AssemblyBody},
    error_mapping::{while_importing, while_writing},
    model::{Model, not_found},
    session::logged,
};

pub(crate) enum Data {
    File(Vec<u8>),
    Folder(FolderFiles),
}

impl Default for Data {
    fn default() -> Self {
        Self::File(Vec::new())
    }
}

/// What is written, and what the user has to know about it.
#[derive(Default)]
pub(crate) struct Contents {
    pub data: Data,
    pub unknown_heights: Vec<BoxedComponent>,
    pub boxes: Vec<BoxedComponent>,
    pub left_out: Vec<LeftOut>,
    pub without_number: Vec<String>,
    pub by_hand: Vec<String>,
    pub copper: Option<CopperToOrder>,
    pub too_fine: TooFine,
    pub switched_off: Vec<SwitchedOff>,
}

impl From<Vec<u8>> for Contents {
    fn from(bytes: Vec<u8>) -> Self {
        Self { data: Data::File(bytes), ..Self::default() }
    }
}

impl Session {
    /// Waits for the 3D shapes of an assembly that are still loading, but for 45 seconds at most (A180).
    pub fn export(&self, request: ExportRequest) -> Result<Exported, SessionError> {
        let contents = contents(&self.view(), &request)?;
        self.write(&request, contents)
    }

    /// Exports several things as they are at one revision (D126, D127).
    ///
    /// All of them are made before the first one is written, and no folder is replaced when somebody else has written
    /// into one of them. When the disk refuses one all the same, the error says which ones are there already.
    pub fn export_all(&self, requests: &[ExportRequest]) -> Result<Vec<Exported>, SessionError> {
        let view = self.view();
        let targets = requests.iter().map(|request| (request.target, request));
        let made = for_each(&view.model().project, targets, |request| contents(&view, request))?;
        for (request, contents) in requests.iter().zip(&made) {
            let ExportRequest { actor, path, overwrite, .. } = request;
            if let Data::Folder(_) = contents.data {
                self.repository.check_export_folder(path, *overwrite, scope(*actor)).map_err(while_writing)?;
            }
        }
        let mut written = Vec::new();
        for (request, contents) in requests.iter().zip(made) {
            match self.write(request, contents) {
                Ok(exported) => written.push(exported),
                Err(error) => return Err(after(&written, error)),
            }
        }
        Ok(written)
    }

    fn write(&self, request: &ExportRequest, contents: Contents) -> Result<Exported, SessionError> {
        let ExportRequest { actor, path, overwrite, .. } = request;
        self.admission().check(*actor)?;
        let Contents {
            data,
            unknown_heights,
            boxes,
            left_out,
            without_number,
            by_hand,
            copper,
            too_fine,
            switched_off,
        } = contents;
        let path = match data {
            Data::File(bytes) => self.repository.write_export(path, &bytes, *overwrite, scope(*actor)),
            Data::Folder(files) => self.repository.write_export_folder(path, &files, *overwrite, scope(*actor)),
        };
        let path = path.map_err(while_writing)?;
        Ok(Exported { path, unknown_heights, boxes, left_out, without_number, by_hand, copper, too_fine, switched_off })
    }

    /// Numbers that a circuit has led to, as CSV.
    pub fn write_table(
        &self,
        actor: Actor,
        path: &Path,
        table: &str,
        overwrite: bool,
    ) -> Result<PathBuf, SessionError> {
        if actor == Actor::Agent {
            check_ending(path, ExportFormat::Csv)?;
        }
        self.write_file(actor, path, table.as_bytes(), overwrite)
    }

    pub(crate) fn write_file(
        &self,
        actor: Actor,
        path: &Path,
        bytes: &[u8],
        overwrite: bool,
    ) -> Result<PathBuf, SessionError> {
        self.admission().check(actor)?;
        self.repository.write_export(path, bytes, overwrite, scope(actor)).map_err(while_writing)
    }

    /// Adds the file's geometry as a fixed feature of `part`, or of a new part when left out.
    pub fn import_step(
        &self,
        actor: Actor,
        base_revision: Option<u64>,
        path: &Path,
        part: Option<PartId>,
    ) -> Result<ChangeOutcome, SessionError> {
        logged(actor, "import", || {
            let mut writer = self.begin(actor, base_revision)?;
            if let Some(part) = part {
                writer.model.built_part(part)?;
            }
            let bytes = self.repository.read_external(path, scope(actor)).map_err(while_importing)?;
            let StoredImport { name: file, is_new } = self.repository.store_import(&bytes).map_err(while_writing)?;
            let commands = import_commands(path, file.clone(), part);
            let result = self.change(&mut writer, actor, &commands, Some("Import STEP".to_owned()));
            if result.is_err()
                && is_new
                && let Err(error) = self.repository.remove_import(&file)
            {
                tracing::warn!(%error, "the copy of a refused import stays in the project");
            }
            result
        })
    }
}

impl ProjectView<'_> {
    /// Fails as an export would, if that is quick to find out. So nobody picks a file or folder in vain.
    pub fn check_export(
        &self,
        target: ExportTarget,
        format: ExportFormat,
        despite_problems: bool,
    ) -> Result<(), SessionError> {
        match (target, format) {
            (ExportTarget::Board(board), ExportFormat::Fabrication) => {
                self.model().board_to_make(board, despite_problems).map(drop)
            }
            // A component can keep these back, too (A534).
            (ExportTarget::Board(board), ExportFormat::Jlcpcb) => {
                self.model().jlcpcb_order(board, despite_problems).map(drop)
            }
            _ => Ok(()),
        }
    }

    /// The same for `export_all`.
    pub fn check_exports(
        &self,
        targets: &[ExportTarget],
        format: ExportFormat,
        despite_problems: bool,
    ) -> Result<(), SessionError> {
        let targets = targets.iter().map(|target| (*target, *target));
        let check = |target| self.check_export(target, format, despite_problems);
        for_each(&self.model().project, targets, check).map(drop)
    }
}

fn import_commands(path: &Path, file: String, part: Option<PartId>) -> Vec<Command> {
    let source_name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let feature = Feature::new(FeatureKind::Imported { file, source_name });
    let add = |part| Command::AddFeature { part, feature, after: None };
    match part {
        Some(part) => vec![add(part)],
        None => {
            let id = PartId::new();
            let name = name_from(&path.file_stem().unwrap_or_default().to_string_lossy());
            let name = name.unwrap_or_else(|| "Imported part".to_owned());
            vec![Command::AddPart { id, name }, add(id)]
        }
    }
}

impl From<ExportItem> for ExportTarget {
    fn from(item: ExportItem) -> Self {
        match item {
            ExportItem::Part(part) => Self::Model(ModelRef::Part(part)),
            ExportItem::Board(board) => Self::Board(board),
        }
    }
}

impl ExportTarget {
    /// What it is called, as long as it is there.
    pub fn name(self, project: &Project) -> Option<&str> {
        match self {
            Self::Model(ModelRef::Part(id)) => project.part(id).map(|part| &*part.name),
            Self::Model(ModelRef::Assembly(id)) => project.assembly(id).map(|assembly| &*assembly.name),
            Self::Drawing(id) => project.drawing(id).map(|drawing| &*drawing.name),
            Self::Circuit(id) => project.circuit(id).map(|circuit| &*circuit.name),
            Self::Board(id) => project.board(id).map(|board| &*board.name),
        }
    }
}

/// Does this for each of several exports. The first error ends it and names its target. Only the boards with errors on
/// them are told all at once, so that the user is asked about them once (A592).
fn for_each<E, T>(
    project: &Project,
    exports: impl Iterator<Item = (ExportTarget, E)>,
    make: impl Fn(E) -> Result<T, SessionError>,
) -> Result<Vec<T>, SessionError> {
    let (mut made, mut with_problems) = (Vec::new(), Vec::new());
    for (target, export) in exports {
        match make(export).map_err(|error| about(target, project, error)) {
            Ok(done) => made.push(done),
            Err(error) if error.code == ErrorCode::BoardHasProblems => with_problems.push(error),
            Err(error) => return Err(error),
        }
    }
    if with_problems.is_empty() {
        return Ok(made);
    }
    let message = with_problems.iter().map(|error| &*error.message).collect::<Vec<_>>().join("; ");
    let boards: Vec<_> = with_problems.into_iter().map(|error| error.details).collect();
    Err(SessionError::new(ErrorCode::BoardHasProblems, message).with_details(json!({ "boards": boards })))
}

/// Says which of several exports went wrong.
fn about(target: ExportTarget, project: &Project, mut error: SessionError) -> SessionError {
    if let Some(name) = target.name(project) {
        error.message = format!("{name}: {}", error.message);
    }
    with_detail(error, "target", json!(target))
}

/// Says what the files and folders are called that are there already, although a later one could not be written.
fn after(written: &[Exported], error: SessionError) -> SessionError {
    let names: Vec<_> = written.iter().filter_map(|one| one.path.file_name()).map(OsStr::to_string_lossy).collect();
    if names.is_empty() { error } else { with_detail(error, "written", json!(names)) }
}

fn with_detail(mut error: SessionError, name: &str, value: Value) -> SessionError {
    match &mut error.details {
        Value::Object(details) => drop(details.insert(name.to_owned(), value)),
        details => *details = json!({ name: value }),
    }
    error
}

fn contents(view: &ProjectView<'_>, request: &ExportRequest) -> Result<Contents, SessionError> {
    let ExportRequest { actor, target, format, path, despite_problems, .. } = request;
    if *actor == Actor::Agent {
        check_ending(path, *format)?;
    }
    match (*target, *format) {
        (ExportTarget::Model(model), ExportFormat::Step) => model_file(view, model, ExchangeFormat::Step),
        (ExportTarget::Model(model), ExportFormat::Stl) => model_file(view, model, ExchangeFormat::Stl),
        (ExportTarget::Drawing(drawing), ExportFormat::Pdf) => {
            Ok(allsmith_drawing_exporter::to_pdf(&view.finished_drawing(drawing)?)?.into())
        }
        (ExportTarget::Drawing(drawing), ExportFormat::Dxf) => {
            Ok(allsmith_drawing_exporter::to_dxf(&view.finished_drawing(drawing)?)?.into())
        }
        (ExportTarget::Board(board), ExportFormat::Fabrication) => view.model().fabrication(board, *despite_problems),
        (ExportTarget::Board(board), ExportFormat::Jlcpcb) => view.model().for_jlcpcb(board, *despite_problems),
        (ExportTarget::Circuit(circuit), ExportFormat::Pdf) => {
            Ok(allsmith_flat_view::pdf(view.model().circuit(circuit)?).into())
        }
        (ExportTarget::Circuit(circuit), ExportFormat::Kicad) => {
            view.model().circuit_for_kicad(circuit, path, view.repository())
        }
        (ExportTarget::Board(board), ExportFormat::Kicad) => {
            view.model().board_for_kicad(board, path, view.repository())
        }
        (_, _) => {
            let message = "models export as step or stl, parts also as 3mf or cutting files, drawings as pdf or dxf, \
                           circuits as pdf or kicad, boards as fabrication files, jlcpcb or kicad, and simulations \
                           as csv";
            Err(SessionError::new(ErrorCode::InvalidArgs, message))
        }
    }
}

/// Agents could otherwise leave files in the project that other programs run or obey.
pub(crate) fn check_ending(path: &Path, format: ExportFormat) -> Result<(), SessionError> {
    let endings: &[&str] = match format {
        ExportFormat::Step => &["step", "stp"],
        ExportFormat::Stl => &["stl"],
        ExportFormat::Pdf => &["pdf"],
        ExportFormat::Dxf | ExportFormat::Cutting => &["dxf"],
        ExportFormat::Fabrication => &["zip"],
        ExportFormat::Csv => &["csv"],
        ExportFormat::ThreeMf => &["3mf"],
        // Folders, whose files have the names that others expect.
        ExportFormat::Jlcpcb | ExportFormat::Kicad => return Ok(()),
    };
    let ending = path.extension().unwrap_or_default();
    if endings.iter().any(|allowed| ending.eq_ignore_ascii_case(allowed)) {
        return Ok(());
    }
    let message = format!("the file name has to end in .{}", endings.join(" or ."));
    Err(SessionError::new(ErrorCode::InvalidArgs, message).with_details(json!({ "field": "path" })))
}

pub(crate) fn scope(actor: Actor) -> ExportScope {
    match actor {
        Actor::User => ExportScope::Anywhere,
        Actor::Agent => ExportScope::ProjectOnly,
    }
}

fn model_file(view: &ProjectView<'_>, model: ModelRef, format: ExchangeFormat) -> Result<Contents, SessionError> {
    let shown: &[AssemblyId] = match &model {
        ModelRef::Part(_) => &[],
        ModelRef::Assembly(assembly) => std::slice::from_ref(assembly),
    };
    view.with_shapes(shown, |current| {
        let (items, mut contents) = items(current, model)?;
        if items.is_empty() {
            return Err(SessionError::new(ErrorCode::InvalidArgs, "the model has no geometry to export"));
        }
        let KernelResponse::File(bytes) = view.kernel(current).call(KernelRequest::Export { items, format })? else {
            return Err(KernelError::Crash.into());
        };
        contents.data = Data::File(bytes);
        contents.switched_off = switched_off(&current.project, model);
        Ok(contents)
    })
}

pub(crate) fn switched_off(project: &Project, model: ModelRef) -> Vec<SwitchedOff> {
    let is_in_file = |part: &&Part| match model {
        ModelRef::Part(id) => part.id == id,
        ModelRef::Assembly(id) => project
            .assembly(id)
            .is_some_and(|assembly| assembly.instances.iter().any(|instance| instance.member == Member::Part(part.id))),
    };
    let of = |part: &Part, feature: &Feature| SwitchedOff { part: part.name.clone(), feature: feature.name.clone() };
    let parts = project.parts.iter().filter(is_in_file);
    parts.flat_map(|part| part.features.iter().filter(|step| step.off).map(move |step| of(part, step))).collect()
}

/// The bodies in a file, and what the user has to know about it.
fn items(current: &Model, model: ModelRef) -> Result<(Vec<ColoredState>, Contents), SessionError> {
    match model {
        ModelRef::Part(id) => {
            let part = current.project.part(id).ok_or_else(|| not_found("part", id))?;
            let placed = |state| {
                let item = PlacedState { name: part.name.clone(), state, transform: Transform::IDENTITY };
                ColoredState { item, color: part.color }
            };
            Ok((current.built_part(id)?.final_state.map(placed).into_iter().collect(), Contents::default()))
        }
        ModelRef::Assembly(id) => {
            let AssemblyBodies { bodies, unknown_heights, boxes, .. } = current.assembly_bodies(id)?;
            let contents = Contents { unknown_heights, boxes, ..Contents::default() };
            let colored = |body: AssemblyBody| ColoredState { item: body.placed, color: body.color };
            Ok((bodies.into_iter().map(colored).collect(), contents))
        }
    }
}
