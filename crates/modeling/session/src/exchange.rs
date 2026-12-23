//! Files in and out: STEP import, model and drawing export.

use std::path::{Path, PathBuf};

use allsmith_doc_model::{Command, Feature, FeatureId, FeatureKind, ModelRef, PartId, Transform, name_from};
use allsmith_kernel_proto::{ExchangeFormat, Kernel, KernelError, KernelRequest, KernelResponse, PlacedState};
use allsmith_project_store::{ExportScope, StoredImport};
use serde_json::json;

use crate::{
    Actor, ChangeOutcome, ErrorCode, ExportFormat, ExportRequest, ExportTarget, Session, SessionError,
    error_mapping::{while_importing, while_writing},
    live_kernel::LiveKernel,
    model::{Model, not_found},
    queries::finished_drawing,
    session::logged,
};

impl Session {
    /// Returns the path that was written.
    pub fn export(&self, request: ExportRequest) -> Result<PathBuf, SessionError> {
        let ExportRequest { actor, target, format, path, overwrite } = request;
        if actor == Actor::Agent {
            check_ending(&path, format)?;
        }
        let sheet = |drawing| finished_drawing(&self.workshop, &self.board.read().model, drawing);
        let bytes = match (target, format) {
            (ExportTarget::Model(model), ExportFormat::Step) => self.model_file(model, ExchangeFormat::Step)?,
            (ExportTarget::Model(model), ExportFormat::Stl) => self.model_file(model, ExchangeFormat::Stl)?,
            (ExportTarget::Drawing(drawing), ExportFormat::Pdf) => allsmith_drawing_exporter::to_pdf(&sheet(drawing)?)?,
            (ExportTarget::Drawing(drawing), ExportFormat::Dxf) => allsmith_drawing_exporter::to_dxf(&sheet(drawing)?)?,
            _ => {
                let message = "models export as step or stl, and drawings as pdf or dxf";
                return Err(SessionError::new(ErrorCode::InvalidArgs, message));
            }
        };
        self.admission().check(actor)?;
        self.repository.write_export(&path, &bytes, overwrite, scope(actor)).map_err(while_writing)
    }

    fn model_file(&self, model: ModelRef, format: ExchangeFormat) -> Result<Vec<u8>, SessionError> {
        let current = &self.board.read().model;
        let items = items(current, model)?;
        if items.is_empty() {
            return Err(SessionError::new(ErrorCode::InvalidArgs, "the model has no geometry to export"));
        }
        let kernel = LiveKernel { workshop: &self.workshop, model: current };
        match kernel.call(KernelRequest::Export { items, format })? {
            KernelResponse::File(bytes) => Ok(bytes),
            _ => Err(KernelError::Crash.into()),
        }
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
    };
    let ending = path.extension().unwrap_or_default();
    if endings.iter().any(|allowed| ending.eq_ignore_ascii_case(allowed)) {
        return Ok(());
    }
    let message = format!("the file name has to end in .{}", endings.join(" or ."));
    Err(SessionError::new(ErrorCode::InvalidArgs, message).with_details(json!({ "field": "path" })))
}

fn scope(actor: Actor) -> ExportScope {
    match actor {
        Actor::User => ExportScope::Anywhere,
        Actor::Agent => ExportScope::ProjectOnly,
    }
}

fn items(current: &Model, model: ModelRef) -> Result<Vec<PlacedState>, SessionError> {
    match model {
        ModelRef::Part(id) => {
            let part = current.project.part(id).ok_or_else(|| not_found("part", id))?;
            let placed = |state| PlacedState { name: part.name.clone(), state, transform: Transform::IDENTITY };
            Ok(current.built_part(id)?.final_state.map(placed).into_iter().collect())
        }
        ModelRef::Assembly(id) => {
            Ok(current.placed(current.assembly(id)?).filter_map(|placed| placed.state()).collect())
        }
    }
}
