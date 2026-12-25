//! Reads the netlists that `kicad-cli sch export netlist --format kicadsexpr` writes.

use std::{
    collections::{BTreeMap, BTreeSet},
    iter::Peekable,
    str::Chars,
};

pub struct KicadNetlist {
    /// The components on the board.
    pub parts: Vec<KicadPart>,
    pub nets: Vec<KicadNet>,
}

/// A component as KiCad lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KicadPart {
    pub reference: String,
    /// `~` where there is none.
    pub value: String,
    pub footprint: String,
    /// All others that say something, with their variables replaced.
    pub fields: BTreeMap<String, String>,
    /// Such as `dnp` and `exclude_from_bom`.
    pub marks: BTreeSet<String>,
}

/// A net as KiCad lists it. A pin that nothing is connected to has one of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KicadNet {
    /// With KiCad's escapes, and with the path of its sheet in front unless it holds everywhere.
    pub name: String,
    pub pins: Vec<PinName>,
}

/// The reference of a component, and the number of one of its pins. For one without a number it is `~`, as in our
/// symbols.
pub type PinName = (String, String);

enum Node {
    Word(String),
    List(Vec<Node>),
}

impl Node {
    fn word(&self) -> &str {
        match self {
            Self::Word(word) => word,
            Self::List(_) => "",
        }
    }

    /// The lists within this one that begin with that word.
    fn lists<'n>(&'n self, name: &'n str) -> impl Iterator<Item = &'n Node> {
        let items = if let Self::List(items) = self { items.as_slice() } else { &[] };
        items.iter().filter(
            move |item| matches!(item, Self::List(words) if words.first().is_some_and(|first| first.word() == name)),
        )
    }

    /// The word behind the name in the first of these lists.
    fn text(&self, name: &str) -> String {
        let list = self.lists(name).next();
        let words = if let Some(Self::List(words)) = list { words.as_slice() } else { &[] };
        words.get(1).map(Node::word).unwrap_or_default().to_owned()
    }

    /// The text of `(field (name "Voltage") "16V")`.
    fn last(&self) -> &str {
        if let Self::List(items) = self { items.last().map_or("", Node::word) } else { "" }
    }
}

pub fn read(text: &str) -> KicadNetlist {
    let root = parse(&mut text.chars().peekable());
    let export = root.lists("export").next().expect("KiCad writes one netlist into the file");
    let parts = export.lists("components").flat_map(|parts| parts.lists("comp"));
    let nets = export.lists("nets").flat_map(|nets| nets.lists("net"));
    KicadNetlist { parts: parts.map(read_part).collect(), nets: nets.map(read_net).collect() }
}

fn read_part(part: &Node) -> KicadPart {
    let fields = part.lists("fields").flat_map(|fields| fields.lists("field"));
    let fields = fields.map(|field| (field.text("name"), field.last().to_owned()));
    let marks = part.lists("property").filter(|property| property.lists("value").next().is_none());
    KicadPart {
        reference: part.text("ref"),
        value: part.text("value"),
        footprint: part.text("footprint"),
        fields: fields.filter(|(name, text)| name != "Footprint" && !matches!(text.as_str(), "" | "~")).collect(),
        marks: marks.map(|mark| mark.text("name")).collect(),
    }
}

fn read_net(net: &Node) -> KicadNet {
    let number = |node: &Node| Some(node.text("pin")).filter(|number| !number.is_empty()).unwrap_or("~".to_owned());
    let pins = net.lists("node").map(|node| (node.text("ref"), number(node))).collect();
    KicadNet { name: net.text("name"), pins }
}

fn parse(letters: &mut Peekable<Chars<'_>>) -> Node {
    let mut open = vec![Vec::new()];
    while let Some(letter) = letters.next() {
        match letter {
            '(' => open.push(Vec::new()),
            ')' => {
                let list = open.pop().expect("a bracket that closes was opened before");
                open.last_mut().expect("something is around every list").push(Node::List(list));
            }
            '"' => {
                let word = quoted(letters);
                open.last_mut().expect("something is around every word").push(Node::Word(word));
            }
            letter if letter.is_whitespace() => {}
            letter => {
                let mut word = String::from(letter);
                while let Some(next) = letters.next_if(|next| !next.is_whitespace() && !matches!(next, '(' | ')')) {
                    word.push(next);
                }
                open.last_mut().expect("something is around every word").push(Node::Word(word));
            }
        }
    }
    Node::List(open.pop().expect("all brackets are closed"))
}

fn quoted(letters: &mut Peekable<Chars<'_>>) -> String {
    let mut word = String::new();
    while let Some(letter) = letters.next() {
        match letter {
            '"' => break,
            '\\' => word.extend(letters.next().map(|letter| if letter == 'n' { '\n' } else { letter })),
            letter => word.push(letter),
        }
    }
    word
}
