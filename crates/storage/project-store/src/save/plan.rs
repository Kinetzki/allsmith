use super::steps::{Change, Step};
use crate::{ProjectFiles, baseline::Baseline};

/// Leaves unchanged files alone. `next` must describe `files`.
pub fn changes_between<'a>(current: &Baseline, next: &Baseline, files: &'a ProjectFiles) -> Vec<Change<'a>> {
    let step = |path: &str| Step { path: path.to_owned(), before: current.digest(path), after: next.digest(path) };
    let written = files.iter().map(|(path, content)| Change { step: step(path), content: Some(content) });
    let removed = current
        .paths()
        .filter(|path| next.digest(path).is_none())
        .map(|path| Change { step: step(path), content: None });
    written.chain(removed).filter(|change| change.step.before != change.step.after).collect()
}
