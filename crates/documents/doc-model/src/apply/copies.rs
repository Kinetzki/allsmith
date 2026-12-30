//! A part once more, with ids of its own.

use std::collections::BTreeMap;

use uuid::{Builder, Uuid};

use crate::{Feature, FeatureKind, Part, PartId, Project, naming::name_of_copy};

const ID_CHARS: usize = 36;
const DIGITS_BEFORE_DASH: usize = 8;

/// `name` is made up when it is empty (A724).
pub(crate) fn copy_of(project: &Project, part: &Part, id: PartId, name: &str) -> Part {
    let name = match name.trim() {
        "" => name_of_copy(&part.name, project.parts.iter().map(|part| part.name.as_str())),
        given => given.to_owned(),
    };
    Part { id, name, features: copied(&part.features, id), ..part.clone() }
}

/// Faces and edges are named after the steps and curves that made them. So ids are replaced in the text of whole steps,
/// wherever they stand.
fn copied(features: &[Feature], copy: PartId) -> Vec<Feature> {
    let ids = features.iter().flat_map(ids_in).map(|id| (id.to_string(), id_in_copy(id, copy).to_string())).collect();
    let text = serde_json::to_string(features).expect("steps have string keys only");
    serde_json::from_str(&with_ids(&text, &ids)).expect("only ids were replaced")
}

fn ids_in(feature: &Feature) -> Vec<Uuid> {
    let mut ids = vec![feature.id.0];
    if let FeatureKind::Sketch { sketch } = &feature.kind {
        ids.extend(sketch.entities.iter().map(|entity| entity.id.0));
        ids.extend(sketch.constraints.iter().map(|constraint| constraint.id.0));
    }
    ids
}

/// The same every time, so that a stored command makes the same part again.
fn id_in_copy(id: Uuid, copy: PartId) -> Uuid {
    Builder::from_random_bytes((id.as_u128() ^ copy.0.as_u128()).to_be_bytes()).into_uuid()
}

fn with_ids(text: &str, ids: &BTreeMap<String, String>) -> String {
    let mut new = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(dash) = rest.find('-') {
        let id = dash.checked_sub(DIGITS_BEFORE_DASH).and_then(|start| {
            let id = ids.get(rest.get(start..start + ID_CHARS)?)?;
            Some((start, id))
        });
        let end = match id {
            Some((start, id)) => {
                new += &rest[..start];
                new += id;
                start + ID_CHARS
            }
            None => {
                new += &rest[..=dash];
                dash + 1
            }
        };
        rest = &rest[end..];
    }
    new + rest
}
