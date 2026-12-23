use std::rc::Rc;

use allsmith_occt_bridge::{Built, OcctError, Origin, Relation, Shape};
use allsmith_shape_refs::names::blend_name;

/// A shape with a persistent name for each of its faces, in face order.
#[derive(Clone)]
pub struct NamedShape {
    pub shape: Shape,
    pub names: Rc<[String]>,
}

impl NamedShape {
    /// Names every face of a new shape. `name_of` gives the name an origin suggests, if any.
    /// Faces nobody can explain are called patches of `feature` between their neighbours.
    pub fn new(built: Built, feature: &str, name_of: impl Fn(&Origin) -> Option<String>) -> Result<Self, OcctError> {
        let mut names = choose(built.shape.face_count(), &built.origins, name_of);
        let unnamed: Vec<usize> = (0..names.len()).filter(|face| names[*face].is_none()).collect();
        // Describing the faces takes far longer than counting them.
        let faces = if unnamed.is_empty() { vec![] } else { built.shape.faces()? };
        for face in unnamed {
            let around = faces[face].neighbors.iter().filter_map(|i| names[*i as usize].as_deref());
            let patch = blend_name(feature, "patch", &around.collect::<Vec<_>>());
            names[face] = Some(patch);
        }
        Ok(Self { shape: built.shape, names: names.into_iter().flatten().collect() })
    }

    /// Names a changed shape after the inputs its faces remain from.
    pub fn carried(built: Built, feature: &str, inputs: &[&NamedShape]) -> Result<Self, OcctError> {
        Self::new(built, feature, |origin| kept_name(origin, inputs))
    }
}

/// The name of the face that `origin` says is still there.
pub fn kept_name(origin: &Origin, inputs: &[&NamedShape]) -> Option<String> {
    let input = inputs.get(origin.operand as usize)?;
    (origin.relation == Relation::Kept).then(|| input.names[origin.source as usize].clone())
}

/// Picks one name per face. What remains of an old face keeps its name, and among several old
/// faces the first input wins, so a flush joined block does not rename the body. The last tie
/// is broken by name, because OCCT's face order may differ from run to run.
fn choose(count: usize, origins: &[Origin], name_of: impl Fn(&Origin) -> Option<String>) -> Vec<Option<String>> {
    let mut best: Vec<Option<(bool, u32, String)>> = vec![None; count];
    for origin in origins {
        let Some(name) = name_of(origin) else { continue };
        let candidate = (origin.relation != Relation::Kept, origin.operand, name);
        let slot = &mut best[origin.face as usize];
        if slot.as_ref().is_none_or(|current| candidate < *current) {
            *slot = Some(candidate);
        }
    }
    best.into_iter().map(|choice| choice.map(|(_, _, name)| name)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn origin(face: u32, relation: Relation, operand: u32, source: u32) -> Origin {
        Origin { face, relation, operand, source, around: vec![] }
    }

    #[test]
    fn t_ref_05_names_do_not_depend_on_the_order_of_origins() {
        let origins = [
            origin(0, Relation::FromEdge, 0, 1),
            origin(0, Relation::Kept, 1, 7),
            origin(0, Relation::Kept, 1, 3),
            origin(1, Relation::FromEdge, 0, 2),
        ];
        let label = |o: &Origin| Some(format!("{}-{}", o.operand, o.source));
        let expected = [Some("1-3".to_owned()), Some("0-2".to_owned()), None];
        assert_eq!(choose(3, &origins, label), expected);
        let reversed: Vec<Origin> = origins.iter().rev().cloned().collect();
        assert_eq!(choose(3, &reversed, label), expected);
    }
}
