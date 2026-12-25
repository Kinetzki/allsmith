//! Names in braces for characters that would end or split one of KiCad's names: `{slash}` stands for `/`.

use std::borrow::Cow;

const NAMED: [(&str, char); 14] = [
    ("dblquote", '"'),
    ("quote", '\''),
    ("lt", '<'),
    ("gt", '>'),
    ("backslash", '\\'),
    ("slash", '/'),
    ("bar", '|'),
    ("comma", ','),
    ("colon", ':'),
    ("space", ' '),
    ("dollar", '$'),
    ("tab", '\t'),
    ("return", '\n'),
    ("brace", '{'),
];
/// Written instead of a brace that would begin one of the names.
const BRACE: &str = "{brace}";
/// Braces after one of these are mark-up, as in `~{RESET}`, or a variable, as in `${VALUE}`.
const BEFORE_MARKUP: [char; 4] = ['~', '^', '_', '$'];
/// What no name of a symbol, a footprint or a library may hold (`LIB_ID::isLegalChar`), and what KiCad drops there.
const NOT_IN_ITEM_NAMES: [char; 5] = ['\\', '<', '>', ':', '"'];
const DROPPED_FROM_ITEM_NAMES: [char; 2] = ['\n', '\r'];

/// Turns `{slash}` into `/`. Mark-up and variables stay as they are.
pub(crate) fn plain(text: &str) -> Cow<'_, str> {
    replaced(text, true, |_, character, plain| plain.push(character))
}

/// The opposite of `plain`: a text that reads `{slash}` stays one.
pub(crate) fn protected(text: &str) -> Cow<'_, str> {
    replaced(text, true, |name, _, written| written.extend([BRACE, name, "}"]))
}

/// The text without blanks at its ends. That is how KiCad takes the fields that every symbol and every sheet has.
pub(crate) fn trimmed(text: &str) -> &str {
    text.trim_matches(is_blank)
}

/// The text with the outermost blanks by their names, so that KiCad does not cut them off.
pub(crate) fn with_named_ends(text: &str) -> Cow<'_, str> {
    let named = |character: Option<char>| {
        let is_it = |(_, named): &&(&str, char)| Some(*named) == character.filter(|character| is_blank(*character));
        NAMED.iter().find(is_it).map(|(name, _)| format!("{{{name}}}"))
    };
    let first = named(text.chars().next());
    let rest = if first.is_some() { &text[1..] } else { text };
    let last = named(rest.chars().next_back());
    let inside = if last.is_some() { &rest[..rest.len() - 1] } else { rest };
    if first.is_none() && last.is_none() {
        return Cow::Borrowed(text);
    }
    Cow::Owned(format!("{}{inside}{}", first.unwrap_or_default(), last.unwrap_or_default()))
}

/// What `wxString::Strip` cuts off.
fn is_blank(character: char) -> bool {
    matches!(character, '\t'..='\r' | ' ')
}

/// The name of a symbol or footprint for people. It has no mark-up.
pub(crate) fn item_name(written: &str) -> String {
    replaced(written, false, |_, character, plain| plain.push(character)).into_owned()
}

/// The opposite of `item_name`, as `EscapeString` does it for `CTX_LIBID`.
pub(crate) fn written_item_name(name: &str) -> String {
    let protected = replaced(name, false, |name, _, written| written.extend([BRACE, name, "}"]));
    let mut written = String::with_capacity(protected.len());
    for character in protected.chars().filter(|character| !DROPPED_FROM_ITEM_NAMES.contains(character)) {
        match NAMED.iter().find(|(_, named)| *named == character && NOT_IN_ITEM_NAMES.contains(named)) {
            Some((name, _)) => written.extend(["{", name, "}"]),
            None => written.push(character),
        }
    }
    written
}

/// Lets `write` put something in place of every name in braces, from the name and its character.
fn replaced(text: &str, keeps_markup: bool, write: impl Fn(&str, char, &mut String)) -> Cow<'_, str> {
    if !text.contains('{') {
        return Cow::Borrowed(text);
    }
    let mut made = String::with_capacity(text.len());
    let mut done = 0;
    while let Some(found) = text[done..].find('{') {
        let at = done + found;
        made.push_str(&text[done..at]);
        let inside = &text[at + 1..];
        let is_named = |name: &str| inside.strip_prefix(name).is_some_and(|rest| rest.starts_with('}'));
        match NAMED.iter().find(|(name, _)| is_named(name)) {
            Some((name, character)) if !(keeps_markup && text[..at].ends_with(BEFORE_MARKUP)) => {
                write(name, *character, &mut made);
                done = at + name.len() + 2;
            }
            _ => {
                made.push('{');
                done = at + 1;
            }
        }
    }
    made.push_str(&text[done..]);
    Cow::Owned(made)
}
