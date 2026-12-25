use allsmith_electronics_model::ComponentModel;

/// Where the files of 3D shapes come from. Offset and rotation of the shapes that are asked for mean nothing.
pub trait ShapeFiles: Send + Sync {
    /// A name for the content of the shape's STEP file. `None` when there is no such file.
    fn content(&self, shape: &ComponentModel) -> Result<Option<String>, String>;
    fn step(&self, shape: &ComponentModel) -> Result<Vec<u8>, String>;
    /// What was kept under this name, if anything.
    fn prepared(&self, name: &str) -> Option<Vec<u8>>;
    /// Not being able to keep it costs time later and nothing else.
    fn keep_prepared(&self, name: &str, form: &[u8]);
}
