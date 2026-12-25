//! Brackets that are missing.

use std::borrow::Cow;

/// How the second and the third release candidate of KiCad 9.0.0 wrote the settings of teardrops. KiCad still reads
/// such files, and one of the demo boards of 9.0.0 is one.
const FORGOTTEN: &str = ")filter_ratio ";
const COMPLETE: &str = ")(filter_ratio ";

/// The file with the brackets that KiCad forgot, each on the line where it belongs.
pub fn completed(text: &str) -> Cow<'_, str> {
    if text.contains(FORGOTTEN) { Cow::Owned(text.replace(FORGOTTEN, COMPLETE)) } else { Cow::Borrowed(text) }
}
