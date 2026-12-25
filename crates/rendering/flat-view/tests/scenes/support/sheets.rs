//! Reads a PDF back with an independent parser and replays what its sheets show.

use std::{collections::BTreeMap, mem};

use lopdf::{Dictionary, Document, Encoding, Object, ObjectId, content::Content, decode_text_string};

const MM_PER_POINT: f64 = 25.4 / 72.0;

/// Everything in millimetres.
pub struct Sheet {
    pub title: String,
    /// To the micrometre.
    pub size: [f64; 2],
    /// From the bottom to the top. A new one begins wherever a colour is chosen.
    pub layers: Vec<Layer>,
    pub words: Vec<Word>,
}

pub struct Layer {
    pub color: [u8; 3],
    /// Both ends and the width.
    pub strokes: Vec<[f64; 5]>,
    /// Of all filled surfaces together.
    pub area: f64,
}

/// A piece of text that can be found but not seen.
#[derive(Debug)]
pub struct Word {
    pub text: String,
    /// Its lower left corner.
    pub at: [f64; 2],
    /// From there to the ends of its lower and of its left side.
    pub sides: [[f64; 2]; 2],
}

pub fn load(file: &[u8]) -> Document {
    Document::load_mem(file).expect("a readable PDF")
}

pub fn title(document: &Document) -> String {
    let info = document.trailer.get(b"Info").and_then(Object::as_reference).unwrap();
    text(document.get_dictionary(info).unwrap(), b"Title")
}

pub fn sheets(document: &Document) -> Vec<Sheet> {
    let mut titles = titles(document);
    let sheets = document
        .get_pages()
        .into_values()
        .map(|id| Sheet { title: titles.remove(&id).expect("the sheet has a title"), ..replay(document, id) });
    let sheets = sheets.collect();
    assert!(titles.is_empty(), "titles without a sheet");
    sheets
}

/// By the sheets that they lead to.
fn titles(document: &Document) -> BTreeMap<ObjectId, String> {
    let outline = document.catalog().unwrap().get(b"Outlines").and_then(Object::as_reference).unwrap();
    let mut next = document.get_dictionary(outline).unwrap().get(b"First").and_then(Object::as_reference).ok();
    let mut titles = BTreeMap::new();
    while let Some(id) = next {
        let item = document.get_dictionary(id).unwrap();
        let [sheet, way] = item.get(b"Dest").and_then(Object::as_array).unwrap().as_slice() else {
            panic!("a title leads to a whole sheet")
        };
        assert_eq!(way.as_name().unwrap(), b"Fit");
        titles.insert(sheet.as_reference().unwrap(), text(item, b"Title"));
        next = item.get(b"Next").and_then(Object::as_reference).ok();
    }
    titles
}

fn text(dictionary: &Dictionary, key: &[u8]) -> String {
    decode_text_string(dictionary.get(key).unwrap()).unwrap()
}

fn numbers(values: &[Object]) -> Vec<f64> {
    values.iter().map(|value| f64::from(value.as_float().expect("a number"))).collect()
}

fn replay(document: &Document, id: ObjectId) -> Sheet {
    let bounds = numbers(document.get_dictionary(id).unwrap().get(b"MediaBox").and_then(Object::as_array).unwrap());
    let [left, bottom, width, height] = bounds[..] else { panic!("a box has four numbers") };
    assert_eq!([left, bottom], [0.0; 2]);
    let fonts = document.get_page_fonts(id).unwrap();
    let fonts: BTreeMap<_, _> =
        fonts.iter().map(|(name, font)| (name.clone(), font.get_font_encoding(document).unwrap())).collect();
    let content = Content::decode(&document.get_page_content(id)).expect("a sheet that can be drawn");
    let mut player = Player { fonts, scale: MM_PER_POINT, ..Player::default() };
    for operation in &content.operations {
        player.play(&operation.operator, &operation.operands);
    }
    assert!(player.path.is_empty(), "every path is drawn");
    let size = [width, height].map(|side| (side * MM_PER_POINT * 1000.0).round() / 1000.0);
    Sheet { title: String::new(), size, layers: player.layers, words: player.words }
}

#[derive(Default)]
struct Player<'a> {
    fonts: BTreeMap<Vec<u8>, Encoding<'a>>,
    font: Vec<u8>,
    scale: f64,
    width: f64,
    path: Vec<Vec<[f64; 2]>>,
    matrix: [f64; 6],
    has_word: bool,
    layers: Vec<Layer>,
    words: Vec<Word>,
}

impl Player<'_> {
    fn play(&mut self, operator: &str, operands: &[Object]) {
        let scaled = |scale: f64| numbers(operands).into_iter().map(|value| value * scale).collect::<Vec<_>>();
        match operator {
            "cm" => {
                let matrix = scaled(1.0);
                assert_eq!(matrix, [matrix[0], 0.0, 0.0, matrix[0], 0.0, 0.0], "only a uniform scale is expected");
                self.scale *= matrix[0];
            }
            "J" | "j" => assert_eq!(numbers(operands), [1.0], "ends and corners are round"),
            "RG" => self.layers.push(Layer { color: color(operands), strokes: Vec::new(), area: 0.0 }),
            "rg" => assert_eq!(self.layer().color, color(operands), "surfaces have the colour of lines"),
            "w" => self.width = scaled(self.scale)[0],
            "m" => self.path.push(vec![scaled(self.scale).try_into().unwrap()]),
            "l" => self.path.last_mut().unwrap().push(scaled(self.scale).try_into().unwrap()),
            "S" => self.stroke(),
            "f" => self.fill(),
            "b" => {
                self.path.iter_mut().for_each(|part| part.push(part[0]));
                let path = self.path.clone();
                self.fill();
                self.path = path;
                self.stroke();
            }
            "BT" | "ET" => self.has_word = false,
            "Tm" => self.matrix = scaled(1.0).try_into().unwrap(),
            "Tf" => {
                self.font = operands[0].as_name().unwrap().to_vec();
                assert_eq!(numbers(&operands[1..]), [1.0]);
            }
            "Tj" => self.show(operands[0].as_str().unwrap()),
            other => panic!("unexpected operator {other}"),
        }
    }

    fn layer(&mut self) -> &mut Layer {
        self.layers.last_mut().expect("a colour is chosen first")
    }

    fn stroke(&mut self) {
        let (path, width) = (mem::take(&mut self.path), self.width);
        for part in path {
            let pieces = part.windows(2).map(|ends| [ends[0][0], ends[0][1], ends[1][0], ends[1][1], width]);
            self.layer().strokes.extend(pieces);
        }
    }

    fn fill(&mut self) {
        for part in mem::take(&mut self.path) {
            let next = part.iter().cycle().skip(1);
            let area: f64 = part.iter().zip(next).map(|([x1, y1], [x2, y2])| (x1 * y2 - x2 * y1) / 2.0).sum();
            self.layer().area += area.abs();
        }
    }

    fn show(&mut self, codes: &[u8]) {
        let text = self.fonts[&self.font].bytes_to_string(codes).unwrap();
        // Letters are as wide and high as the matrix says.
        let [a, b, c, d, x, y] = self.matrix.map(|value| value * self.scale);
        let wide = codes.len() as f64;
        self.matrix[4] += wide * self.matrix[0];
        self.matrix[5] += wide * self.matrix[1];
        if mem::replace(&mut self.has_word, true) {
            let word = self.words.last_mut().unwrap();
            word.text.push_str(&text);
            word.sides[0][0] += wide * a;
            word.sides[0][1] += wide * b;
        } else {
            self.words.push(Word { text, at: [x, y], sides: [[wide * a, wide * b], [c, d]] });
        }
    }
}

fn color(operands: &[Object]) -> [u8; 3] {
    let channels: Vec<u8> = numbers(operands).into_iter().map(|part| (part * 255.0).round() as u8).collect();
    channels.try_into().unwrap()
}
