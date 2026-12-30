//! Files for 3D printing. A 3MF file is three texts in a ZIP file (A771).

use std::{
    collections::HashMap,
    fmt::Write as _,
    io::{Cursor, Write as _},
};

use allsmith_mesh_data::Mesh;
use thiserror::Error;
use zip::{CompressionMethod, DateTime, ZipWriter, write::SimpleFileOptions};

const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
<Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/>
</Types>
"#;
const RELATIONSHIPS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Target="/3D/3dmodel.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>
</Relationships>
"#;
const MODEL_HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">
<metadata name="Application">allsmith</metadata>
<resources>
"#;

pub struct ToPrint<'a> {
    pub name: &'a str,
    /// One for each body.
    pub meshes: Vec<&'a Mesh>,
}

#[derive(Debug, Error)]
pub enum NotPrinted {
    #[error("the surface of {name} is not closed, so nobody could print it")]
    NotClosed { name: String },
    #[error("the file could not be packed: {0}")]
    Failed(#[from] zip::result::ZipError),
}

/// Writes one object for each part, where it stands in its own coordinates.
pub fn printing(parts: &[ToPrint]) -> Result<Vec<u8>, NotPrinted> {
    let mut model = MODEL_HEAD.to_owned();
    let mut build = String::new();
    for (index, part) in parts.iter().enumerate() {
        let id = index + 1;
        let surface = Surface::of(part).ok_or_else(|| NotPrinted::NotClosed { name: part.name.to_owned() })?;
        put(&mut model, format_args!("<object id=\"{id}\" type=\"model\" name=\"{}\"><mesh>\n", escaped(part.name)));
        surface.write(&mut model);
        model.push_str("</mesh></object>\n");
        put(&mut build, format_args!("<item objectid=\"{id}\"/>\n"));
    }
    put(&mut model, format_args!("</resources>\n<build>\n{build}</build>\n</model>\n"));
    // The same parts always give the same file.
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .last_modified_time(DateTime::default());
    let mut package = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, text) in
        [("[Content_Types].xml", CONTENT_TYPES), ("_rels/.rels", RELATIONSHIPS), ("3D/3dmodel.model", &model)]
    {
        package.start_file(name, options)?;
        package.write_all(text.as_bytes()).map_err(zip::result::ZipError::from)?;
    }
    Ok(package.finish()?.into_inner())
}

#[derive(Default)]
struct Surface {
    points: Vec<[f32; 3]>,
    triangles: Vec<[u32; 3]>,
}

impl Surface {
    /// None if a triangle has no neighbour at one of its edges.
    fn of(part: &ToPrint) -> Option<Self> {
        let mut surface = Self::default();
        part.meshes.iter().for_each(|mesh| surface.add(mesh));
        let mut open: HashMap<[u32; 2], i32> = HashMap::new();
        for [a, b, c] in &surface.triangles {
            for (from, to) in [(a, b), (b, c), (c, a)] {
                let (edge, way) = if from < to { ([*from, *to], 1) } else { ([*to, *from], -1) };
                *open.entry(edge).or_default() += way;
            }
        }
        let is_closed = !surface.triangles.is_empty() && open.values().all(|ways| *ways == 0);
        is_closed.then_some(surface)
    }

    /// Each face of a mesh has points of its own, also where it meets another one. Points of different bodies stay
    /// apart, because bodies that only touch would no longer be closed each by itself.
    fn add(&mut self, mesh: &Mesh) {
        let mut known: HashMap<[u32; 3], u32> = HashMap::new();
        let points: Vec<u32> = mesh
            .positions
            .as_chunks()
            .0
            .iter()
            .map(|point: &[f32; 3]| {
                // Adding zero turns -0 into 0.
                let point = point.map(|number| number + 0.0);
                *known.entry(point.map(f32::to_bits)).or_insert_with(|| {
                    self.points.push(point);
                    self.points.len() as u32 - 1
                })
            })
            .collect();
        let corners = mesh.indices.as_chunks().0.iter().map(|ids: &[u32; 3]| ids.map(|id| points[id as usize]));
        self.triangles.extend(corners.filter(|[a, b, c]| a != b && b != c && c != a));
    }

    fn write(&self, model: &mut String) {
        model.push_str("<vertices>\n");
        for [x, y, z] in &self.points {
            put(model, format_args!("<vertex x=\"{x}\" y=\"{y}\" z=\"{z}\"/>\n"));
        }
        model.push_str("</vertices>\n<triangles>\n");
        for [a, b, c] in &self.triangles {
            put(model, format_args!("<triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"/>\n"));
        }
        model.push_str("</triangles>\n");
    }
}

fn put(text: &mut String, more: std::fmt::Arguments) {
    // Writing to a string cannot fail.
    let _ = text.write_fmt(more);
}

/// XML has no way to write control characters, nor the two that are no characters.
fn escaped(name: &str) -> String {
    let mut text = String::with_capacity(name.len());
    for character in name.chars() {
        match character {
            '&' => text.push_str("&amp;"),
            '<' => text.push_str("&lt;"),
            '>' => text.push_str("&gt;"),
            '"' => text.push_str("&quot;"),
            '\u{fffe}' | '\u{ffff}' => text.push(' '),
            _ if character.is_control() => text.push(' '),
            _ => text.push(character),
        }
    }
    text
}
