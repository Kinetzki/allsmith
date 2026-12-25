//! How vias are closed: `(tenting (front yes) (back no)) (capping yes) ...`, for the whole board or for one via.

use crate::{
    KicadError,
    left_out::LeftOuts,
    reader::{List, shortened},
};

/// Pairs are front and back.
#[derive(Clone, Copy)]
pub struct Closing {
    /// Under the solder mask.
    pub is_tented: [bool; 2],
    pub is_covered: [bool; 2],
    pub is_plugged: [bool; 2],
    pub is_capped: bool,
    pub is_filled: bool,
}

impl Closing {
    pub const NONE: Self = Self {
        is_tented: [false; 2],
        is_covered: [false; 2],
        is_plugged: [false; 2],
        is_capped: false,
        is_filled: false,
    };

    /// Whether the list is one of the ways to close a via. If so, it is read. What it leaves open is as in `usual`.
    pub fn takes(&mut self, list: &mut List<'_, '_>, usual: &Self) -> Result<bool, KicadError> {
        match list.name() {
            "tenting" => self.is_tented = read_sides(list, usual.is_tented)?,
            "covering" => self.is_covered = read_sides(list, usual.is_covered)?,
            "plugging" => self.is_plugged = read_sides(list, usual.is_plugged)?,
            "capping" => self.is_capped = read_choice(list)?.unwrap_or(usual.is_capped),
            "filling" => self.is_filled = read_choice(list)?.unwrap_or(usual.is_filled),
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Lists in what a via differs from the board, or the board from what the model can say.
    pub fn note(&self, usual: &Self, whose: &str, list: &List<'_, '_>, left_out: &mut LeftOuts) {
        let differences = [
            ("tenting", self.is_tented != usual.is_tented),
            ("covering", self.is_covered != usual.is_covered),
            ("plugging", self.is_plugged != usual.is_plugged),
            ("capping", self.is_capped != usual.is_capped),
            ("filling", self.is_filled != usual.is_filled),
        ];
        for (what, _) in differences.into_iter().filter(|(_, is_different)| *is_different) {
            left_out.add(&format!("{what} of {whose}"), list);
        }
    }
}

/// `(front yes) (back none)`, or `front back` and `none` in files before KiCad 10.
fn read_sides(list: &mut List<'_, '_>, usual: [bool; 2]) -> Result<[bool; 2], KicadError> {
    let mut sides = usual;
    while let Some(mut item) = list.next_list()? {
        match item.name() {
            "front" => sides[0] = read_choice(&mut item)?.unwrap_or(usual[0]),
            "back" => sides[1] = read_choice(&mut item)?.unwrap_or(usual[1]),
            "none" => sides = usual,
            _ => return Err(item.error("a via is closed on its front or its back")),
        }
    }
    Ok(sides)
}

/// None stands for what is usual, and no word at all for yes.
fn read_choice(list: &mut List<'_, '_>) -> Result<Option<bool>, KicadError> {
    let Some(word) = list.next_word()? else { return Ok(Some(true)) };
    match word.raw() {
        "yes" => Ok(Some(true)),
        "no" => Ok(Some(false)),
        "none" => Ok(None),
        other => Err(list.error_at(word, format!("`{}` is neither yes, no nor none", shortened(other)))),
    }
}
