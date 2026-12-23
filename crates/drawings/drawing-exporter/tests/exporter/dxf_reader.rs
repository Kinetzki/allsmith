//! A small strict DXF reader. It panics on anything that a CAD program could stumble over.

use std::collections::BTreeSet;

pub struct Dxf {
    pub header: Vec<(i32, String)>,
    pub layers: Vec<Record>,
    pub line_types: Vec<Record>,
    pub entities: Vec<Record>,
}

#[derive(Debug, Clone)]
pub struct Record {
    pub kind: String,
    pub tags: Vec<(i32, String)>,
}

impl Record {
    pub fn get(&self, code: i32) -> Option<&str> {
        self.tags.iter().find(|(tag, _)| *tag == code).map(|(_, value)| value.as_str())
    }

    pub fn number(&self, code: i32) -> f64 {
        self.numbers(code)[0]
    }

    pub fn numbers(&self, code: i32) -> Vec<f64> {
        self.tags.iter().filter(|(tag, _)| *tag == code).map(|(_, value)| value.parse().unwrap()).collect()
    }

    pub fn layer(&self) -> &str {
        self.get(8).expect("a layer")
    }

    pub fn points(&self) -> Vec<[f64; 2]> {
        match self.kind.as_str() {
            "LWPOLYLINE" => {
                let points: Vec<_> = self.numbers(10).into_iter().zip(self.numbers(20)).map(|(x, y)| [x, y]).collect();
                assert_eq!(points.len(), self.number(90) as usize);
                points
            }
            "LINE" => (10..12).map(|code| [self.number(code), self.number(code + 10)]).collect(),
            "SOLID" => (10..13).map(|code| [self.number(code), self.number(code + 10)]).collect(),
            other => panic!("{other} has no points"),
        }
    }

    pub fn text(&self) -> String {
        decode(self.get(1).expect("a text"))
    }
}

impl Dxf {
    pub fn header(&self, name: &str) -> &[(i32, String)] {
        let start =
            self.header.iter().position(|(code, value)| *code == 9 && value == name).expect("a header variable");
        let rest = &self.header[start + 1..];
        &rest[..rest.iter().position(|(code, _)| *code == 9).unwrap_or(rest.len())]
    }

    pub fn on_layer(&self, layer: &str) -> Vec<&Record> {
        self.entities.iter().filter(|entity| entity.layer() == layer).collect()
    }

    pub fn texts(&self) -> Vec<String> {
        self.entities.iter().filter(|entity| entity.kind == "TEXT").map(Record::text).collect()
    }
}

pub fn read(bytes: &[u8]) -> Dxf {
    assert!(bytes.is_ascii(), "AutoCAD 2000 files are plain text");
    let text = std::str::from_utf8(bytes).unwrap();
    let body = text.strip_suffix("\r\n").expect("a final line end");
    let lines: Vec<&str> = body.split("\r\n").collect();
    assert_eq!(lines.len() % 2, 0, "codes and values come in pairs");
    let tags: Vec<(i32, String)> = lines
        .chunks(2)
        .map(|pair| {
            assert!(!pair.concat().contains(|c: char| c.is_ascii_control()), "{pair:?}");
            (pair[0].parse().unwrap_or_else(|_| panic!("{:?} is no group code", pair[0])), pair[1].to_owned())
        })
        .collect();
    assert_eq!(tags.last().unwrap(), &(0, "EOF".to_owned()));

    let mut sections = Vec::new();
    let mut rest = &tags[..tags.len() - 1];
    while !rest.is_empty() {
        assert_eq!(rest[0], (0, "SECTION".to_owned()));
        let end = rest.iter().position(|tag| *tag == (0, "ENDSEC".to_owned())).expect("a section end");
        sections.push((rest[1].1.clone(), rest[2..end].to_vec()));
        rest = &rest[end + 1..];
    }
    let names: Vec<&str> = sections.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["HEADER", "CLASSES", "TABLES", "BLOCKS", "ENTITIES", "OBJECTS"]);

    let table_records = records(&sections[2].1);
    let of_kind =
        |kind: &str| -> Vec<Record> { table_records.iter().filter(|record| record.kind == kind).cloned().collect() };
    let dxf = Dxf {
        header: sections[0].1.clone(),
        layers: of_kind("LAYER"),
        line_types: of_kind("LTYPE"),
        entities: records(&sections[4].1),
    };
    let all: Vec<Record> = sections[2..].iter().flat_map(|(_, tags)| records(tags)).collect();
    check_references(&dxf, &all, &of_kind("STYLE"));
    dxf
}

fn records(tags: &[(i32, String)]) -> Vec<Record> {
    let mut records: Vec<Record> = Vec::new();
    for (code, value) in tags {
        if *code == 0 {
            records.push(Record { kind: value.clone(), tags: Vec::new() });
        } else {
            records.last_mut().expect("a record before its tags").tags.push((*code, value.clone()));
        }
    }
    records
}

fn check_references(dxf: &Dxf, all: &[Record], styles: &[Record]) {
    let number = |hex: &str| u32::from_str_radix(hex, 16).expect("a handle");
    let handles: Vec<u32> = all.iter().filter_map(|record| record.get(5).or(record.get(105))).map(number).collect();
    let known: BTreeSet<u32> = handles.iter().copied().collect();
    assert_eq!(known.len(), handles.len(), "handles are unique");
    assert!(number(&dxf.header("$HANDSEED")[0].1) > *known.last().unwrap());
    for record in all {
        for code in [330, 350] {
            let owner = record.get(code).map_or(0, number);
            assert!(owner == 0 || known.contains(&owner), "{record:?}");
        }
    }
    let named = |records: &[Record], name: &str| records.iter().any(|record| record.get(2) == Some(name));
    for entity in &dxf.entities {
        assert!(named(&dxf.layers, entity.layer()), "{entity:?}");
        assert!(entity.get(7).is_none_or(|style| named(styles, style)), "{entity:?}");
    }
    for layer in &dxf.layers {
        assert!(named(&dxf.line_types, layer.get(6).unwrap()), "{layer:?}");
    }
}

/// What a CAD program shows for a stored text: `\U+XXXX` first, then carets, then `%%` codes.
fn decode(stored: &str) -> String {
    let mut units: Vec<u16> = Vec::new();
    let mut rest = stored;
    while let Some(first) = rest.chars().next() {
        if let Some(escape) = rest.strip_prefix("\\U+") {
            units.push(u16::from_str_radix(&escape[..4], 16).expect("four digits"));
            rest = &escape[4..];
        } else {
            units.extend(first.encode_utf16(&mut [0; 2]).iter());
            rest = &rest[1..];
        }
    }
    let text = String::from_utf16(&units).expect("valid UTF-16");
    assert!(!text.contains("%%"), "{text:?} would show a special sign");

    let mut shown = String::new();
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        if character == '^' {
            assert_eq!(characters.next(), Some(' '), "{text:?} contains a control character");
        }
        shown.push(character);
    }
    shown.replace('\u{200B}', "")
}
