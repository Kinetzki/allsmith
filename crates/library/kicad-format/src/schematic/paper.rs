//! The sizes of pages: `(paper "A4" portrait)` or `(paper "User" 200 150)`.

use allsmith_electronics_model::{Length, Size, limits::MAX_PAGE};

use crate::{
    KicadError,
    reader::{List, shortened},
};

const MIL: Length = Length::from_nm(25_400);
/// KiCad's smallest page is an inch wide and high.
pub(crate) const MIN_SIDE: Length = Length::from_um(25_400);

const fn mm(width: i64, height: i64) -> Size {
    Size::new(Length::from_um(width * 1000), Length::from_um(height * 1000))
}

const fn mil(width: i64, height: i64) -> Size {
    Size::new(Length::from_nm(width * MIL.nm()), Length::from_nm(height * MIL.nm()))
}

/// Lying, as in `PAGE_INFO::standardPageSizes`.
const PAPERS: [(&str, Size); 15] = [
    ("A5", mm(210, 148)),
    ("A4", mm(297, 210)),
    ("A3", mm(420, 297)),
    ("A2", mm(594, 420)),
    ("A1", mm(841, 594)),
    ("A0", mm(1189, 841)),
    ("A", mil(11_000, 8_500)),
    ("B", mil(17_000, 11_000)),
    ("C", mil(22_000, 17_000)),
    ("D", mil(34_000, 22_000)),
    ("E", mil(44_000, 34_000)),
    ("GERBER", mil(32_000, 32_000)),
    ("USLetter", mil(11_000, 8_500)),
    ("USLegal", mil(14_000, 8_500)),
    ("USLedger", mil(17_000, 11_000)),
];

/// What a file without a paper gets.
pub(super) const USUAL: Size = mm(297, 210);

/// What KiCad calls a page of this size, and whether it stands upright.
pub(crate) fn name_of(size: Size) -> Option<(&'static str, bool)> {
    let named = |wanted: Size| PAPERS.iter().find(|(_, known)| *known == wanted).map(|(name, _)| *name);
    let turned = || named(Size::new(size.height, size.width));
    named(size).map(|name| (name, false)).or_else(|| Some((turned()?, true)))
}

pub(super) fn read(list: &mut List<'_, '_>) -> Result<Size, KicadError> {
    let word = list.word()?;
    let name = word.text();
    let size = if name.eq_ignore_ascii_case("User") {
        Size::new(side(list)?, side(list)?)
    } else {
        let known = PAPERS.iter().find(|(paper, _)| name.eq_ignore_ascii_case(paper));
        known
            .map(|(_, size)| *size)
            .ok_or_else(|| list.error_at(word, format!("`{}` is no paper that KiCad knows", shortened(&name))))?
    };
    Ok(match list.next_word()? {
        // A size of somebody's own that is higher than wide already stays as it is.
        Some(word) if word.raw() == "portrait" => Size::new(size.smaller(), size.width.max(size.height)),
        _ => size,
    })
}

fn side(list: &mut List<'_, '_>) -> Result<Length, KicadError> {
    Ok(list.distance()?.clamp(MIN_SIDE, MAX_PAGE))
}
