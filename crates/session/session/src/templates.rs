//! Parts that are made by a table instead of by hand (D149).

use allsmith_doc_model::{Command, PartId, Project};
use allsmith_part_templates::{StandardKind, Template, standard};
use serde::Serialize;
use ts_rs::TS;

use crate::{ChangeOutcome, Session, SessionError, StandardPartRequest, labels::ADD_STANDARD_PART, session::logged};

/// A part that was asked for by its kind and size.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct MadePart {
    pub outcome: ChangeOutcome,
    pub part: PartId,
    /// False if the project had the same one already, which then is this one (A742).
    pub is_new: bool,
}

impl Session {
    pub fn add_standard_part(&self, request: StandardPartRequest) -> Result<MadePart, SessionError> {
        let StandardPartRequest { actor, base_revision, kind, size, length } = request;
        logged(actor, "add_standard_part", || {
            let mut writer = self.begin(actor, base_revision)?;
            let Making { part, commands } = making(&writer.model.project, kind, &size, length)?;
            let outcome = self.change_if_any(&mut writer, actor, &commands, ADD_STANDARD_PART)?;
            Ok(MadePart { outcome, part, is_new: !commands.is_empty() })
        })
    }
}

pub(crate) struct Making {
    pub part: PartId,
    /// None if the project has the part already.
    pub commands: Vec<Command>,
}

pub(crate) fn making(
    project: &Project,
    kind: StandardKind,
    size: &str,
    length: Option<f64>,
) -> Result<Making, SessionError> {
    let template = standard(kind, size, length)?;
    if let Some(part) = project.parts.iter().find(|part| template.is(part)) {
        return Ok(Making { part: part.id, commands: Vec::new() });
    }
    let part = PartId::new();
    let Template { name, color, material, features } = template;
    let mut commands = vec![Command::AddPart { id: part, name }];
    commands.extend(features.into_iter().map(|feature| Command::AddFeature { part, feature, after: None }));
    commands.push(Command::SetPartLook { part, color, material });
    Ok(Making { part, commands })
}
