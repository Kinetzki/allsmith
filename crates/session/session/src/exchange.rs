//! Files in and out: STEP import, model and drawing export.

use std::path::{Path, PathBuf};

use allsmith_doc_model::{
    AssemblyId, Command, Feature, FeatureId, FeatureKind, ModelRef, PartId, Transform, name_from,
};
use allsmith_kernel_proto::{ExchangeFormat, Kernel, KernelError, KernelRequest, KernelResponse, PlacedState};
use allsmith_kicad_format::LeftOut;
use allsmith_project_store::{ExportScope, FolderFiles, StoredImport};
use serde_json::json;

use crate::{
    Actor, BoxedComponent, ChangeOutcome, CopperToOrder, ErrorCode, ExportFormat, ExportRequest, ExportTarget,
    Exported, ProjectView, Session, SessionError, TooFine,
    bodies::AssemblyBodies,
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
}

impl From<Vec<u8>> for Contents {
    fn from(bytes: Vec<u8>) -> Self {
        Self { data: Data::File(bytes), ..Self::default() }
    }
}

impl Session {
    /// Waits for the 3D shapes of an assembly that are still loading, but for 45 seconds at most (A180).
    pub fn export(&self, request: ExportRequest) -> Result<Exported, SessionError> {
        let ExportRequest { actor, target, format, path, overwrite, despite_problems } = request;
        if actor == Actor::Agent {
            check_ending(&path, format)?;
        }
        let view = self.view();
        let contents = match (target, format) {
            (ExportTarget::Model(model), ExportFormat::Step) => model_file(&view, model, ExchangeFormat::Step)?,
            (ExportTarget::Model(model), ExportFormat::Stl) => model_file(&view, model, ExchangeFormat::Stl)?,
            (ExportTarget::Drawing(drawing), ExportFormat::Pdf) => {
                allsmith_drawing_exporter::to_pdf(&view.finished_drawing(drawing)?)?.into()
            }
            (ExportTarget::Drawing(drawing), ExportFormat::Dxf) => {
                allsmith_drawing_exporter::to_dxf(&view.finished_drawing(drawing)?)?.into()
            }
            (ExportTarget::Board(board), ExportFormat::Fabrication) => {
                view.model().fabrication(board, despite_problems)?
            }
            (ExportTarget::Board(board), ExportFormat::Jlcpcb) => view.model().for_jlcpcb(board, despite_problems)?,
            (ExportTarget::Circuit(circuit), ExportFormat::Pdf) => {
                allsmith_flat_view::pdf(view.model().circuit(circuit)?).into()
            }
            (ExportTarget::Circuit(circuit), ExportFormat::Kicad) => view.model().circuit_for_kicad(circuit, &path)?,
            (ExportTarget::Board(board), ExportFormat::Kicad) => view.model().board_for_kicad(board, &path)?,
            (_, _) => {
                let message = "models export as step or stl, drawings as pdf or dxf, circuits as pdf or kicad, \
                               boards as fabrication files, jlcpcb or kicad, and simulations as csv";
                return Err(SessionError::new(ErrorCode::InvalidArgs, message));
            }
        };
        self.admission().check(actor)?;
        let Contents { data, unknown_heights, boxes, left_out, without_number, by_hand, copper, too_fine } = contents;
        let path = match data {
            Data::File(bytes) => self.repository.write_export(&path, &bytes, overwrite, scope(actor)),
            Data::Folder(files) => self.repository.write_export_folder(&path, &files, overwrite, scope(actor)),
        };
        let path = path.map_err(while_writing)?;
        Ok(Exported { path, unknown_heights, boxes, left_out, without_number, by_hand, copper, too_fine })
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
        self.admission().check(actor)?;
        self.repository.write_export(path, table.as_bytes(), overwrite, scope(actor)).map_err(while_writing)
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

fn import_commands(path: &Path, file: String, part: Option<PartId>) -> Vec<Command> {
    let source_name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let kind = FeatureKind::Imported { file, source_name };
    let feature = Feature { id: FeatureId::new(), name: String::new(), kind };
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

/// Agents could otherwise leave files in the project that other programs run or obey.
fn check_ending(path: &Path, format: ExportFormat) -> Result<(), SessionError> {
    let endings: &[&str] = match format {
        ExportFormat::Step => &["step", "stp"],
        ExportFormat::Stl => &["stl"],
        ExportFormat::Pdf => &["pdf"],
        ExportFormat::Dxf => &["dxf"],
        ExportFormat::Fabrication => &["zip"],
        ExportFormat::Csv => &["csv"],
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
        Ok(contents)
    })
}

/// The bodies in a file, and what the user has to know about it.
fn items(current: &Model, model: ModelRef) -> Result<(Vec<PlacedState>, Contents), SessionError> {
    match model {
        ModelRef::Part(id) => {
            let part = current.project.part(id).ok_or_else(|| not_found("part", id))?;
            let placed = |state| PlacedState { name: part.name.clone(), state, transform: Transform::IDENTITY };
            Ok((current.built_part(id)?.final_state.map(placed).into_iter().collect(), Contents::default()))
        }
        ModelRef::Assembly(id) => {
            let AssemblyBodies { bodies, unknown_heights, boxes } = current.assembly_bodies(id)?;
            let contents = Contents { unknown_heights, boxes, ..Contents::default() };
            Ok((bodies.into_iter().map(|body| body.placed).collect(), contents))
        }
    }
}
