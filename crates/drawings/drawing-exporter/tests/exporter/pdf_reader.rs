//! Reads an exported PDF back with an independent parser and replays its page.

use std::collections::BTreeMap;

use lopdf::{Dictionary, Document, Object, content::Content};

const MM_PER_POINT: f64 = 25.4 / 72.0;

pub struct PdfPage {
    /// Millimetres.
    pub size: [f64; 2],
    pub strokes: Vec<Stroke>,
    pub fills: Vec<Vec<[f64; 2]>>,
    pub texts: Vec<PdfText>,
    pub font_file: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct Stroke {
    pub points: Vec<[f64; 2]>,
    pub is_closed: bool,
    pub width: f64,
    pub dash: Vec<f64>,
}

#[derive(Debug, Clone)]
pub struct PdfText {
    pub content: String,
    pub at: [f64; 2],
    pub width: f64,
    pub glyphs: Vec<u16>,
}

impl PdfPage {
    pub fn text(&self, content: &str) -> &PdfText {
        let found = self.texts.iter().find(|text| text.content == content);
        found.unwrap_or_else(|| panic!("{content:?} is not among {:?}", self.contents()))
    }

    pub fn contents(&self) -> Vec<&str> {
        self.texts.iter().map(|text| text.content.as_str()).collect()
    }
}

pub fn read(bytes: &[u8]) -> PdfPage {
    let document = Document::load_mem(bytes).expect("a readable PDF");
    let pages = document.get_pages();
    assert_eq!(pages.len(), 1);
    let page_id = pages[&1];
    let page = document.get_dictionary(page_id).unwrap();
    let media_box: Vec<f64> = numbers(page.get(b"MediaBox").unwrap().as_array().unwrap());
    assert_eq!(media_box[..2], [0.0, 0.0]);

    let fonts = document.get_page_fonts(page_id).unwrap();
    assert_eq!(fonts.len(), 1);
    let font = Font::read(&document, fonts[b"F1".as_slice()]);
    let content = Content::decode(&document.get_page_content(page_id)).expect("valid page content");
    let mut page = PdfPage {
        size: [media_box[2] * MM_PER_POINT, media_box[3] * MM_PER_POINT],
        strokes: Vec::new(),
        fills: Vec::new(),
        texts: Vec::new(),
        font_file: font.file.clone(),
    };
    replay(&content, &font, &mut page);
    page
}

fn numbers(values: &[Object]) -> Vec<f64> {
    values.iter().map(|value| f64::from(value.as_float().expect("a number"))).collect()
}

fn replay(content: &Content, font: &Font, page: &mut PdfPage) {
    let mut scale = MM_PER_POINT;
    let (mut width, mut dash, mut size) = (1.0, Vec::new(), 0.0);
    let mut path: Vec<[f64; 2]> = Vec::new();
    let mut text_at = [0.0; 2];
    for operation in &content.operations {
        let operands = &operation.operands;
        let values = || numbers(operands);
        match operation.operator.as_str() {
            "cm" => {
                let m = values();
                assert_eq!([m[1], m[2], m[4], m[5]], [0.0; 4], "only a uniform scale is expected");
                assert_eq!(m[0], m[3]);
                scale *= m[0];
            }
            "w" => width = values()[0] * scale,
            "d" => dash = numbers(operands[0].as_array().unwrap()).into_iter().map(|length| length * scale).collect(),
            "J" | "j" => {}
            "m" => {
                assert!(path.is_empty(), "each path has one part");
                path.push(values().iter().map(|v| v * scale).collect::<Vec<_>>().try_into().unwrap());
            }
            "l" => path.push(values().iter().map(|v| v * scale).collect::<Vec<_>>().try_into().unwrap()),
            operator @ ("S" | "s") => page.strokes.push(Stroke {
                points: std::mem::take(&mut path),
                is_closed: operator == "s",
                width,
                dash: dash.clone(),
            }),
            "f" => page.fills.push(std::mem::take(&mut path)),
            "BT" => text_at = [0.0; 2],
            "Tf" => {
                assert_eq!(operands[0].as_name().unwrap(), b"F1");
                size = f64::from(operands[1].as_float().unwrap()) * scale;
            }
            "Td" => text_at = values().iter().map(|v| v * scale).collect::<Vec<_>>().try_into().unwrap(),
            "Tj" => {
                let bytes = operands[0].as_str().unwrap();
                let codes = units(bytes);
                page.texts.push(PdfText {
                    content: codes.iter().map(|code| font.meaning[code].as_str()).collect(),
                    at: text_at,
                    width: codes.iter().map(|code| font.widths[usize::from(*code) - 1]).sum::<f64>() / 1000.0 * size,
                    glyphs: codes.iter().map(|code| font.glyphs[usize::from(*code)]).collect(),
                });
            }
            "ET" => {}
            other => panic!("unexpected operator {other}"),
        }
    }
}

fn units(bytes: &[u8]) -> Vec<u16> {
    assert_eq!(bytes.len() % 2, 0);
    bytes.chunks(2).map(|pair| u16::from_be_bytes([pair[0], pair[1]])).collect()
}

struct Font {
    /// The glyph of each code.
    glyphs: Vec<u16>,
    meaning: BTreeMap<u16, String>,
    widths: Vec<f64>,
    file: Vec<u8>,
}

impl Font {
    fn read(document: &Document, font: &Dictionary) -> Self {
        assert_eq!(font.get(b"Subtype").unwrap().as_name().unwrap(), b"Type0");
        assert_eq!(font.get(b"Encoding").unwrap().as_name().unwrap(), b"Identity-H");
        let stream = |dictionary: &Dictionary, key: &[u8]| {
            let id = dictionary.get(key).unwrap().as_reference().unwrap();
            let stream = document.get_object(id).unwrap().as_stream().unwrap();
            stream.decompressed_content().unwrap_or_else(|_| stream.content.clone())
        };
        let descendants = font.get(b"DescendantFonts").unwrap().as_array().unwrap();
        let descendant = document.get_dictionary(descendants[0].as_reference().unwrap()).unwrap();
        let widths = descendant.get(b"W").unwrap().as_array().unwrap();
        assert_eq!(widths[0].as_i64().unwrap(), 1);
        let descriptor = descendant.get(b"FontDescriptor").unwrap().as_reference().unwrap();
        Self {
            glyphs: units(&stream(descendant, b"CIDToGIDMap")),
            meaning: unicode_map(&String::from_utf8(stream(font, b"ToUnicode")).unwrap()),
            widths: numbers(widths[1].as_array().unwrap()),
            file: stream(document.get_dictionary(descriptor).unwrap(), b"FontFile2"),
        }
    }
}

/// Reads the `<code> <text>` lines of a character map, both in hexadecimal.
fn unicode_map(cmap: &str) -> BTreeMap<u16, String> {
    let units = |hex: &str| -> Vec<u16> {
        let digits = hex.trim_matches(['<', '>']);
        (0..digits.len()).step_by(4).map(|at| u16::from_str_radix(&digits[at..at + 4], 16).unwrap()).collect()
    };
    let lines = cmap.lines().skip_while(|line| !line.ends_with("beginbfchar")).filter(|line| line.starts_with('<'));
    lines
        .map(|line| {
            let (code, text) = line.split_once(' ').unwrap();
            (units(code)[0], String::from_utf16(&units(text)).unwrap())
        })
        .collect()
}
