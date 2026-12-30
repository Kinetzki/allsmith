//! The table above the title block. That one is 180 wide and 36 high, with its lower right corner 10 mm from the edges
//! of the sheet.

use allsmith_doc_model::{Drawing, InstanceId, Sheet, ViewDirection};
use allsmith_drawing_engine::ListedPart;
use allsmith_sheet_model::{RenderedPartsList, SheetCell};

use crate::support::*;

fn listed(count: usize) -> Vec<ListedPart> {
    (1..=count).map(|number| part(&format!("Part {number}"), number, "Steel")).collect()
}

fn part(name: &str, quantity: usize, material: &str) -> ListedPart {
    let instances = (0..quantity).map(|_| InstanceId::new()).collect();
    ListedPart { name: name.to_owned(), material: material.to_owned(), instances }
}

fn assembly(listed: Vec<ListedPart>) -> Model {
    let instance = listed.first().and_then(|part| part.instances.first()).copied();
    let topology = block([40.0, 20.0, 10.0], 3.0);
    let part = TestPart { instance, topology, transform: allsmith_doc_model::Transform::IDENTITY };
    Model { parts: vec![part], listed, ..Model::default() }
}

fn sheet(width: f64, height: f64) -> Sheet {
    Sheet { width, height, ..Sheet::default() }
}

fn listing(sheet: Sheet) -> Drawing {
    let views = vec![view(1, [100.0, 100.0], exploded(ViewDirection::Front, 0.0))];
    Drawing { sheet, parts_list: true, ..drawing(views, vec![]) }
}

fn list_on(sheet: Sheet, parts: Vec<ListedPart>) -> RenderedPartsList {
    render_with(&listing(sheet), &assembly(parts)).0.parts_list.expect("the drawing shows it")
}

/// The texts of each row, from the bottom up.
fn rows(list: &RenderedPartsList) -> Vec<Vec<&str>> {
    let mut rows: Vec<(f64, Vec<&str>)> = Vec::new();
    for SheetCell { at, text, .. } in &list.cells {
        match rows.last_mut() {
            Some((y, texts)) if (*y - at[1]).abs() < 1e-9 => texts.push(text),
            _ => rows.push((at[1], vec![text])),
        }
    }
    assert!(rows.windows(2).all(|pair| pair[1].0 > pair[0].0), "each row stands above the one before");
    rows.into_iter().map(|(_, texts)| texts).collect()
}

#[test]
fn t_draw_26_each_part_has_a_line_above_the_heading() {
    let parts = vec![part("Base", 1, "Steel"), part("Screw M3", 12, ""), part("Lid", 2, "PETG")];
    let list = list_on(Sheet::default(), parts);
    assert_eq!((&list.left_out, &list.problem), (&vec![], &None));
    assert_eq!(
        rows(&list),
        [
            ["No.", "Qty", "Name", "Material"],
            ["1", "1", "Base", "Steel"],
            ["2", "12", "Screw M3", ""],
            ["3", "2", "Lid", "PETG"],
        ]
    );
    // The title block reaches from (230, 10) to (410, 46).
    for (index, SheetCell { at, size, text_height, .. }) in list.cells.iter().enumerate() {
        let (row, column) = (index / 4, index % 4);
        assert_close(*at, [230.0 + [0.0, 15.0, 30.0, 120.0][column], 46.0 + 5.5 * row as f64], "a corner");
        assert_close(*size, [[15.0, 15.0, 90.0, 60.0][column], 5.5], "a size");
        assert_eq!(*text_height, 2.5);
    }
}

#[test]
fn t_draw_26_forty_lines_are_the_most() {
    let large = || sheet(1189.0, 841.0);
    for count in [1, 40] {
        let list = list_on(large(), listed(count));
        assert_eq!((rows(&list).len(), list.left_out.len()), (count + 1, 0));
    }
    for (count, last) in [(41, "1 more part does not fit here"), (100, "60 more parts do not fit here")] {
        let list = list_on(large(), listed(count));
        let shown = rows(&list);
        assert_eq!((shown.len(), shown[40][2], shown[41].as_slice()), (42, "Part 40", [last].as_slice()));
        let names: Vec<String> = (41..=count).map(|number| format!("Part {number}")).collect();
        assert_eq!(list.left_out, names);
        let SheetCell { at, size, .. } = list.cells.last().unwrap();
        assert_eq!((at[0], size[0]), (999.0, 180.0), "it is as wide as the whole list");
    }
}

/// Between the title block and the border of an A4 sheet on its side there is room for 154 mm, and that is 28 rows.
#[test]
fn t_draw_26_what_does_not_fit_on_the_sheet_is_named() {
    let lying = || sheet(297.0, 210.0);
    let full = list_on(lying(), listed(27));
    assert_eq!((rows(&full).len(), full.left_out.len()), (28, 0));
    let list = list_on(lying(), listed(30));
    let shown = rows(&list);
    assert_eq!((shown.len(), shown[27].as_slice()), (28, ["4 more parts do not fit here"].as_slice()));
    assert_eq!(list.left_out, ["Part 27", "Part 28", "Part 29", "Part 30"]);
    let top = list.cells.iter().map(|cell| cell.at[1] + cell.size[1]).fold(0.0, f64::max);
    assert!(top <= 200.0 + 1e-9, "it stays inside of the border: {top}");
}

/// A sheet of half the height of A4 has everything at half its size.
#[test]
fn t_draw_26_a_small_sheet_has_a_small_list() {
    let list = list_on(sheet(148.0, 105.0), listed(2));
    let SheetCell { at, size, text_height, .. } = &list.cells[0];
    assert_close(*at, [148.0 - 5.0 - 90.0, 5.0 + 18.0], "right above the title block");
    assert_close(*size, [7.5, 2.75], "half as large");
    assert_eq!(*text_height, 1.25);

    for (width, height) in [(148.0, 105.0), (105.0, 148.0), (210.0, 58.0), (20.0, 20.0)] {
        let list = list_on(sheet(width, height), listed(27));
        assert!(list.left_out.is_empty(), "even a sheet of {width} x {height} has room for 27 parts");
    }
}

#[test]
fn t_draw_26_without_an_assembly_the_list_says_why_it_is_empty() {
    let problem = |drawing: &Drawing, model: &Model| {
        let list = render_with(drawing, model).0.parts_list.unwrap();
        assert!(list.cells.is_empty() && list.left_out.is_empty(), "{list:?}");
        list.problem.unwrap()
    };
    let of_a_part =
        Drawing { parts_list: true, ..drawing(vec![view(1, [100.0, 100.0], base(ViewDirection::Front))], vec![]) };
    assert_eq!(problem(&of_a_part, &assembly(listed(2))), "no view shows an assembly");
    assert_eq!(problem(&listing(Sheet::default()), &assembly(vec![])), "the assembly has no parts");
    let deleted = Model { error: Some("the assembly was deleted".to_owned()), ..Model::default() };
    assert_eq!(problem(&listing(Sheet::default()), &deleted), "the assembly was deleted");

    let hidden = Drawing { parts_list: false, ..listing(Sheet::default()) };
    assert_eq!(render_with(&hidden, &assembly(listed(2))).0.parts_list, None);
}
