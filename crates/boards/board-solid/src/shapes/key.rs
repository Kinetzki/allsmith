use allsmith_electronics_model::{ComponentModel, Ratio};
use allsmith_kernel_proto::StateId;
use sha2::{Digest, Sha256};

/// Which file a shape comes from and how it is scaled. Where it stands does not change the shape.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct ShapeKey {
    pub file: String,
    copy: Option<String>,
    scale: [Ratio; 3],
}

impl ShapeKey {
    pub fn of(model: &ComponentModel) -> Self {
        Self { file: model.file.clone(), copy: model.copy.clone(), scale: model.scale }
    }

    /// The shape without its place.
    pub fn model(&self) -> ComponentModel {
        ComponentModel {
            file: self.file.clone(),
            copy: self.copy.clone(),
            offset: Default::default(),
            rotation: Default::default(),
            scale: self.scale,
        }
    }

    pub fn scale(&self) -> [f64; 3] {
        self.scale.map(f64::from)
    }

    /// The same for all shapes that look the same, whatever their files are called.
    pub fn name(&self, content: &str) -> String {
        let [x, y, z] = self.scale();
        format!("{content} scaled by {x}, {y}, {z}")
    }
}

/// `name` is that of a shape's content and scale.
pub(crate) fn state_of(name: &str) -> StateId {
    StateId(Sha256::new_with_prefix("3D shape ").chain_update(name).finalize().into())
}
