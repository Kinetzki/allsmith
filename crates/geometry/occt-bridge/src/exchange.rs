use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::{
    OcctError, PlacedShape, Shape,
    ffi::bridge::{self, ItemColor},
};

/// OCCT keeps the settings for STEP files in tables that all threads share, and fills them on first use without a
/// lock. Two threads at that moment can end the process.
fn one_at_a_time() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    TURN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Writes one product, or an assembly when there are several items or the item is placed. `colors` are those of the
/// items in sRGB. Items with the same shape are one product, which has the colour of the last of them.
pub fn write_step(items: &[PlacedShape], colors: &[Option<[u8; 3]>]) -> Result<Vec<u8>, OcctError> {
    let named = |item: &PlacedShape| PlacedShape { name: step_text(&item.name), ..item.clone() };
    let items = PlacedShape::to_ffi(&items.iter().map(named).collect::<Vec<_>>());
    let colors = (0..).zip(colors).filter_map(|(item, color)| Some(ItemColor { item, color: (*color)? }));
    let _turn = one_at_a_time();
    Ok(bridge::write_step(&items, &colors.collect::<Vec<_>>())?)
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
    let _turn = one_at_a_time();
    let content = bridge::read_step(bytes)?;
    Ok(StepContent { solids: Shape::from_operands(content.solids), left_out: content.left_out })
}

/// A STEP file with colours, with at least one solid.
pub struct ColoredContent {
    pub solids: Vec<Shape>,
    /// sRGB, one for each face, solid after solid.
    pub colors: Vec<[u8; 3]>,
    /// How many shapes are no solids or could not be read.
    pub left_out: u32,
}

/// Stretches the solids along the file's x, y and z. Other files that this one refers to are not
/// opened. For bad bytes and bad numbers the same holds as in `read_step`.
pub fn read_colored_step(bytes: &[u8], scale: [f64; 3]) -> Result<ColoredContent, OcctError> {
    let _turn = one_at_a_time();
    let content = bridge::read_colored_step(bytes, &scale)?;
    Ok(ColoredContent {
        solids: Shape::from_operands(content.solids),
        colors: content.colors.as_chunks().0.to_vec(),
        left_out: content.left_out,
    })
}
