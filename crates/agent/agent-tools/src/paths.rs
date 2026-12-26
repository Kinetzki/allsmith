//! Takes paths outside the project out of texts, because they tell more about the user's computer than an agent needs.

use std::path::Path;

/// Longest first. `Debug` doubles the backslashes.
const VERBATIM: [&str; 4] = [r"\\\\?\\", r"\\\\.\\", r"\\?\", r"\\.\"];

/// Paths inside `project` begin with `<project>` afterwards. All others are `<path>`.
///
/// Windows allows spaces in names, so nothing tells where a path without quotes ends. Everything up to the next sign that
/// no path can hold, or the next field of the entry, goes with it.
pub fn hidden(text: &str, project: &Path) -> String {
    let project = project.to_string_lossy();
    let mut shown = String::with_capacity(text.len());
    let mut rest = text;
    let mut before = None;
    while let Some(next) = rest.chars().next() {
        let Some(root) = root(rest, before) else {
            shown.push(next);
            before = Some(next);
            rest = &rest[next.len_utf8()..];
            continue;
        };
        let (path, after) = rest.split_at(root + end(&rest[root..]));
        match below(path, &project) {
            Some(inside) => shown.extend(["<project>", inside]),
            None => shown.push_str("<path>"),
        }
        before = path.chars().next_back();
        rest = after;
    }
    shown
}

/// How long the beginning is that makes this a path: a drive, a share, or the prefix that turns off all rules.
fn root(text: &str, before: Option<char>) -> Option<usize> {
    if let Some(prefix) = VERBATIM.iter().find(|prefix| text.starts_with(**prefix)).map(|prefix| prefix.len()) {
        return Some(prefix + drive(&text[prefix..]).unwrap_or(0));
    }
    let follows_name = before.is_some_and(char::is_alphanumeric);
    if let Some(drive) = drive(text).filter(|_| !follows_name) {
        return Some(drive);
    }
    // Of an address such as `http://`, or of a relative path that `Debug` has written.
    let goes_on =
        follows_name || before.is_some_and(|sign| is_separator(sign) || matches!(sign, ':' | '.' | '_' | '-'));
    let name = text.trim_start_matches(is_separator);
    let slashes = text.len() - name.len();
    (!goes_on && slashes >= 2 && name.starts_with(char::is_alphanumeric)).then_some(slashes)
}

fn drive(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let is_drive =
        bytes.len() > 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && is_separator(bytes[2].into());
    is_drive.then_some(3)
}

fn end(path: &str) -> usize {
    let is_end = |(at, sign): (usize, char)| match sign {
        ':' | '"' | '<' | '>' | '|' | '*' | '?' | '\n' | '\r' => true,
        ' ' => is_field(&path[at + 1..]),
        _ => false,
    };
    path.char_indices().find(|found| is_end(*found)).map_or(path.len(), |(at, _)| at)
}

/// Whether this goes on like `name=value`, as the entries of the log do.
fn is_field(text: &str) -> bool {
    let name = text.trim_start_matches(|sign: char| sign.is_ascii_lowercase() || matches!(sign, '_' | '.'));
    name.len() < text.len() && name.starts_with('=')
}

/// What follows the folder in a path that leads into it.
fn below<'t>(path: &'t str, folder: &str) -> Option<&'t str> {
    let mut rest = without_prefix(path);
    for (index, name) in names(without_prefix(folder)).enumerate() {
        let inner = rest.trim_start_matches(is_separator);
        if index > 0 && inner.len() == rest.len() {
            return None;
        }
        let found = inner.get(..name.len())?;
        if !found.chars().flat_map(char::to_lowercase).eq(name.chars().flat_map(char::to_lowercase)) {
            return None;
        }
        rest = &inner[name.len()..];
    }
    // A sentence can go on after the folder, but then no other folder may come.
    let is_sentence = rest.starts_with([' ', ',', ';', ')']) && !rest.contains(is_separator);
    let is_inside = rest.is_empty() || rest.starts_with(is_separator) || is_sentence;
    (is_inside && names(rest).all(|name| name != "..")).then_some(rest)
}

fn names(path: &str) -> impl Iterator<Item = &str> {
    path.split(is_separator).filter(|name| !name.is_empty())
}

fn without_prefix(path: &str) -> &str {
    VERBATIM.iter().find_map(|prefix| path.strip_prefix(prefix)).unwrap_or(path)
}

fn is_separator(sign: char) -> bool {
    matches!(sign, '\\' | '/')
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROJECT: &str = r"C:\Users\Jo Doe\Work\Plate";

    fn shown(text: &str) -> String {
        hidden(text, Path::new(PROJECT))
    }

    #[test]
    fn t_tools_27_paths_elsewhere_are_taken_out_in_every_form() {
        for (text, expected) in [
            (r"cause=C:\Users\Jo Doe\secret.txt", "cause=<path>"),
            (r#"folder="C:\\Users\\Jo Doe\\Other" code="OK""#, r#"folder="<path>" code="OK""#),
            (r"read D:/keys/a b/c.pem tool=x", "read <path> tool=x"),
            (r"C:\Jo\a.step: The file is missing", "<path>: The file is missing"),
            (r"on \\server\share\Jo\x.json", "on <path>"),
            (r#"on "\\\\server\\share\\Jo" now"#, r#"on "<path>" now"#),
            ("on //server/share/Jo", "on <path>"),
            (r"\\?\C:\Users\Jo\x", "<path>"),
            (r#""\\\\?\\C:\\Users\\Jo""#, r#""<path>""#),
            ("file:///C:/Users/Jo/x.html", "file:///<path>"),
            (r"('C:\Users\O'Brien\x')", "('<path>"),
            (r"C:\Übung\größe.txt|E:\x", "<path>|<path>"),
        ] {
            assert_eq!(shown(text), expected, "{text}");
        }
    }

    #[test]
    fn t_tools_27_paths_in_the_project_stay_readable() {
        for (text, expected) in [
            (r"C:\Users\Jo Doe\Work\Plate\parts\a.json", r"<project>\parts\a.json"),
            (r#"path="C:\\Users\\Jo Doe\\Work\\Plate\\parts" n=1"#, r#"path="<project>\\parts" n=1"#),
            ("c:/users/jo doe/work/plate/x tool=a", "<project>/x tool=a"),
            (r"\\?\C:\Users\Jo Doe\Work\Plate\lock", r"<project>\lock"),
            (r"C:\Users\Jo Doe\Work\Plate is locked", "<project> is locked"),
        ] {
            assert_eq!(shown(text), expected, "{text}");
        }
    }

    #[test]
    fn t_tools_27_a_neighbour_of_the_project_is_no_part_of_it() {
        for text in [
            r"C:\Users\Jo Doe\Work\Plate2\x",
            r"C:\Users\Jo Doe\Work\Plate 2\x",
            r"C:\Users\Jo Doe\Work\Plate\..\Other\x",
            r"C:\Users\Jo Doe\Work",
            r"D:\Users\Jo Doe\Work\Plate\x",
        ] {
            assert_eq!(shown(text), "<path>", "{text}");
        }
    }

    #[test]
    fn t_tools_27_texts_without_paths_stay_as_they_are() {
        for text in [
            "",
            "2026-12-27T10:00:00.1Z  INFO tool call tool=\"add_part\" code=\"OK\" duration_ms=12",
            "the port is open at http://127.0.0.1:46464/mcp",
            r"imports\motor.step and out/box.step",
            r#"path="imports\\motor.step""#,
            "1/2 a // b C: \\ ratio 1:2",
        ] {
            assert_eq!(shown(text), text);
        }
    }
}
