use std::{
    collections::HashMap,
    io::{Cursor, Read},
};

use allsmith_flat_files::{NotPrinted, ToPrint, printing};
use allsmith_mesh_data::Mesh;
use zip::ZipArchive;

/// A box from `low` to `high`, where each side has corners of its own, as the kernel makes them.
fn block(low: [f32; 3], high: [f32; 3]) -> Mesh {
    let mut mesh = Mesh::default();
    for axis in 0..3 {
        for (is_high, corners) in [(false, [[0, 0], [0, 1], [1, 1], [1, 0]]), (true, [[0, 0], [1, 0], [1, 1], [0, 1]])]
        {
            let first = mesh.positions.len() as u32 / 3;
            for [a, b] in corners {
                let mut at = [0.0; 3];
                at[axis] = if is_high { high[axis] } else { low[axis] };
                for (other, side) in [((axis + 1) % 3, a), ((axis + 2) % 3, b)] {
                    at[other] = if side == 1 { high[other] } else { low[other] };
                }
                mesh.positions.extend(at);
            }
            mesh.indices.extend([0, 1, 2, 0, 2, 3].map(|corner| first + corner));
        }
    }
    mesh
}

fn unpacked(bytes: &[u8]) -> HashMap<String, String> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let names: Vec<String> = archive.file_names().map(|name| name.unwrap().into_owned()).collect();
    let text = |name: &String| {
        let mut text = String::new();
        archive.by_name(name).unwrap().read_to_string(&mut text).unwrap();
        (name.clone(), text)
    };
    names.iter().map(text).collect()
}

/// The numbers of all elements of a kind.
fn numbers<T: std::str::FromStr>(text: &str, element: &str) -> Vec<[T; 3]> {
    let begin = format!("<{element} ");
    let number = |quoted: &str| quoted.parse().ok();
    text.split(&begin)
        .skip(1)
        .map(|element| {
            let values: Vec<T> = element.split('>').next().unwrap().split('"').filter_map(number).collect();
            <[T; 3]>::try_from(values).ok().expect("three numbers")
        })
        .collect()
}

#[test]
fn t_flatfile_04_each_part_is_an_object_of_its_own() {
    let (arm, plate) = (block([-0.0, 0.0, 0.0], [10.0, 20.5, 3.0]), block([-5.0; 3], [5.0; 3]));
    let parts = [ToPrint { name: "Arm", meshes: vec![&arm] }, ToPrint { name: "Plate", meshes: vec![&plate] }];
    let bytes = printing(&parts).unwrap();
    assert_eq!(bytes, printing(&parts).unwrap(), "the same parts give the same file");
    let files = unpacked(&bytes);
    let mut names: Vec<_> = files.keys().map(String::as_str).collect();
    names.sort_unstable();
    assert_eq!(names, ["3D/3dmodel.model", "[Content_Types].xml", "_rels/.rels"]);
    assert!(files["_rels/.rels"].contains("Target=\"/3D/3dmodel.model\""));

    let model = &files["3D/3dmodel.model"];
    assert!(model.contains("<model unit=\"millimeter\" "));
    assert!(model.contains("<build>\n<item objectid=\"1\"/>\n<item objectid=\"2\"/>\n</build>"));
    let objects: Vec<&str> = model.split("<object ").skip(1).collect();
    for (object, (id, name, low, high)) in
        objects.iter().zip([(1, "Arm", [0.0; 3], [10.0, 20.5, 3.0]), (2, "Plate", [-5.0; 3], [5.0; 3])])
    {
        assert!(object.starts_with(&format!("id=\"{id}\" type=\"model\" name=\"{name}\">")), "{object}");
        let points: Vec<[f32; 3]> = numbers(object, "vertex");
        assert_eq!(points.len(), 8, "each corner is there once");
        assert!(points.iter().all(|point| (0..3).all(|axis| [low[axis], high[axis]].contains(&point[axis]))));
        assert!(!object.contains("\"-0\""));
        let triangles: Vec<[u32; 3]> = numbers(object, "triangle");
        assert_eq!(triangles.len(), 12);
        let mut edges: HashMap<(u32, u32), usize> = HashMap::new();
        for [a, b, c] in triangles {
            [(a, b), (b, c), (c, a)].into_iter().for_each(|edge| *edges.entry(edge).or_default() += 1);
        }
        assert!(edges.iter().all(|((a, b), count)| *count == 1 && edges.get(&(*b, *a)) == Some(&1)));
    }
    assert_eq!(objects.len(), 2);
}

#[test]
fn t_flatfile_04_any_name_can_be_written() {
    let mesh = block([0.0; 3], [1.0; 3]);
    let named = |name| ToPrint { name, meshes: vec![&mesh] };
    let bytes =
        printing(&[named("<A & \"B\">"), named("Größe\u{7} 3 mm\u{ffff}"), named("Same"), named("Same")]).unwrap();
    let model = &unpacked(&bytes)["3D/3dmodel.model"];
    for name in ["&lt;A &amp; &quot;B&quot;&gt;", "Größe  3 mm "] {
        assert!(model.contains(&format!("name=\"{name}\"")), "{name}");
    }
    assert_eq!(model.matches("name=\"Same\"").count(), 2);
}

#[test]
fn t_flatfile_04_a_surface_with_a_gap_is_refused_with_its_name() {
    let whole = block([0.0; 3], [1.0; 3]);
    let mut open = whole.clone();
    open.indices.truncate(open.indices.len() - 3);
    let mut inside_out = whole.clone();
    inside_out.indices.swap(0, 1);
    for broken in [&open, &inside_out, &Mesh::default()] {
        let parts = [ToPrint { name: "Good", meshes: vec![&whole] }, ToPrint { name: "Cover", meshes: vec![broken] }];
        let error = printing(&parts).unwrap_err();
        assert!(matches!(&error, NotPrinted::NotClosed { name } if name == "Cover"), "{error}");
    }
}

/// Two boxes that stand side by side share a wall. As one surface, its edges would have four triangles.
#[test]
fn t_flatfile_04_bodies_of_a_part_that_touch_are_closed_each_by_itself() {
    let (left, right) = (block([0.0; 3], [1.0; 3]), block([1.0, 0.0, 0.0], [2.0, 1.0, 1.0]));
    let bytes = printing(&[ToPrint { name: "Pair", meshes: vec![&left, &right] }]).unwrap();
    let model = &unpacked(&bytes)["3D/3dmodel.model"];
    assert_eq!((numbers::<f32>(model, "vertex").len(), numbers::<u32>(model, "triangle").len()), (16, 24));
}

/// Faces that shrink to a line, as some at the tip of a cone do.
#[test]
fn t_flatfile_04_triangles_without_an_area_are_dropped() {
    let mut mesh = block([0.0; 3], [1.0; 3]);
    mesh.positions.extend([0.0, 0.0, 0.0]);
    let last = mesh.positions.len() as u32 / 3 - 1;
    mesh.indices.extend([0, last, 1]);
    let bytes = printing(&[ToPrint { name: "Cone", meshes: vec![&mesh] }]).unwrap();
    assert_eq!(numbers::<u32>(&unpacked(&bytes)["3D/3dmodel.model"], "triangle").len(), 12);
}
