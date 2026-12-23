use crate::{OcctError, PlacedShape, Shape, ffi::bridge};

/// Writes one product, or an assembly when there are several items or the item is placed.
pub fn write_step(items: &[PlacedShape]) -> Result<Vec<u8>, OcctError> {
    let named = |item: &PlacedShape| PlacedShape { name: step_text(&item.name), ..item.clone() };
    Ok(bridge::write_step(&PlacedShape::to_ffi(&items.iter().map(named).collect::<Vec<_>>()))?)
}

/// OCCT escapes quotes but writes other alphabets as UTF-8, which older readers garble. STEP
/// has its own notation for them.
fn step_text(name: &str) -> String {
    let mut text = String::new();
    for letter in name.chars() {
        match u32::from(letter) {
            0x20..0x7f => text.push(letter),
            0..0x20 | 0x7f => text.push(' '),
            code @ 0x80..=0xffff => text.push_str(&format!(r"\X2\{code:04X}\X0\")),
            code => text.push_str(&format!(r"\X4\{code:08X}\X0\")),
        }
    }
    text
}

/// What a STEP file holds, with at least one solid.
pub struct StepContent {
    /// In file order.
    pub solids: Vec<Shape>,
    /// How many shapes are no solids or could not be read.
    pub left_out: u32,
}

/// The bytes may come from anyone, but only an error is promised for bad ones, not that OCCT
/// survives them: call this in the worker.
pub fn read_step(bytes: &[u8]) -> Result<StepContent, OcctError> {
    let content = bridge::read_step(bytes)?;
    let solids = content.solids.into_iter().map(|solid| Shape(solid.shape)).collect();
    Ok(StepContent { solids, left_out: content.left_out })
}
