//! Puts the lines of a file together to statements, without their comments.

/// The largest file that is read.
pub const MAX_BYTES: usize = 2 * 1024 * 1024;

const ENCRYPTED: &str = "$cdnencstart";
const COMMANDS: &str = ".control";

#[derive(Debug)]
pub struct Statement {
    /// Where it begins, counted from 1.
    pub line: usize,
    pub text: String,
}

impl Statement {
    pub fn first_word(&self) -> &str {
        self.text.split_whitespace().next().unwrap_or_default()
    }

    /// Whether it stands for lines that nobody can read. They are not in its text.
    pub fn is_encrypted(&self) -> bool {
        begins_with(&self.text, ENCRYPTED)
    }
}

/// The text of a file, with its lines ended by `\n` or `\r`. Fails with the reason when it cannot be one. Older files are
/// Latin-1, where every byte is a letter.
pub fn decoded(file: &[u8]) -> Result<String, &'static str> {
    if file.len() > MAX_BYTES {
        return Err("it is larger than 2 MB");
    }
    if file.contains(&0) {
        return Err("it is not a text file");
    }
    Ok(match str::from_utf8(file) {
        Ok(text) => text.trim_start_matches('\u{feff}').replace("\r\n", "\n"),
        Err(_) => file.iter().copied().map(char::from).collect::<String>().replace("\r\n", "\n"),
    })
}

/// Fails with the reason when nothing in the file can be used.
pub fn split(lines: &[&str]) -> Result<Vec<Statement>, &'static str> {
    let mut statements: Vec<Statement> = Vec::new();
    let mut hidden_until = None;
    for (index, line) in lines.iter().copied().enumerate() {
        if let Some(end) = hidden_until {
            if begins_with(line, end) {
                hidden_until = None;
            }
            continue;
        }
        if line.starts_with('*') && line.to_ascii_lowercase().contains("ltspice encrypted file") {
            return Err("it is encrypted");
        }
        let text = if begins_with(line, ENCRYPTED) { line } else { without_comment(line) };
        match (text.strip_prefix('+'), statements.last_mut()) {
            _ if text.is_empty() => continue,
            (Some(more), Some(statement)) => {
                statement.text.push(' ');
                statement.text.push_str(more.trim_start());
                continue;
            }
            _ => statements.push(Statement { line: index + 1, text: text.to_owned() }),
        }
        if begins_with(text, ENCRYPTED) {
            hidden_until = Some("$cdnencfinish");
        } else if begins_with(text, COMMANDS) {
            hidden_until = Some(".endc");
        }
    }
    Ok(statements)
}

/// `*` and `$` begin a comment at the start of a line, `;` and `//` anywhere outside of quotes. Within a line `$` does so
/// only between blanks, because names have it too.
fn without_comment(line: &str) -> &str {
    if line.starts_with(['*', '$']) {
        return "";
    }
    let is_blank = |sign: Option<char>| sign.is_none_or(char::is_whitespace);
    let mut end = 0;
    while let Some(sign) = line[end..].chars().next() {
        let rest = &line[end + sign.len_utf8()..];
        let is_comment = match sign {
            ';' => true,
            '/' => rest.starts_with('/'),
            '$' => is_blank(line[..end].chars().next_back()) && is_blank(rest.chars().next()),
            _ => false,
        };
        if is_comment {
            break;
        }
        // One that is closed on another line would hide the comment behind it.
        let quoted = ['\'', '"'].contains(&sign).then(|| rest.find(sign)).flatten();
        end += sign.len_utf8() + quoted.map_or(0, |closed| closed + 1);
    }
    line[..end].trim_end()
}

fn begins_with(text: &str, start: &str) -> bool {
    text.get(..start.len()).is_some_and(|text| text.eq_ignore_ascii_case(start))
}
