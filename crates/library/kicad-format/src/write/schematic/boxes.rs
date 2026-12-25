//! The boxes on the first sheet that stand for the further ones.

use allsmith_electronics_model::{Horizontal, Length, Point, Size, TextPlace, TextStyle, Vertical};

use super::sheet::Sheet;
use crate::{
    schematic::{GRID, upper_edge},
    write::{list::Lists, symbol::HIDDEN},
};

/// Ten by five steps of KiCad's grid of 100 mil.
const SIZE: Size = Size::new(Length::from_um(25_400), Length::from_um(12_700));
/// From one box to the next, so that there is room for the names.
const APART: Size = Size::new(Length::from_um(38_100), Length::from_um(20_320));
/// From the right edge of the page to the first box.
const BESIDE: i64 = 10 * GRID;
/// KiCad puts name and file so far above and below a box.
const NAME_ABOVE: i64 = 711_600;
const FILE_BELOW: i64 = 584_600;

/// They stand in columns to the right of the page, so that the page looks as it does here.
pub(super) fn write_boxes(lists: &mut Lists, sheets: &[Sheet], project: &str) {
    let Some((first, others)) = sheets.split_first() else { return };
    let upper = upper_edge(first.size().height).nm();
    let rows = (first.size().height.nm() / APART.height.nm()).max(1);
    let left = first.size().width.nm() / GRID * GRID + BESIDE;
    let mut boxes: Vec<(String, Point, &Sheet)> = Vec::with_capacity(others.len());
    for (sheet, index) in others.iter().zip(0..) {
        let (column, row) = (index / rows, index % rows);
        let at = Point::nm(left + column * APART.width.nm(), upper - (row + 1) * APART.height.nm());
        boxes.push((sheet.id(), at, sheet));
    }
    boxes.sort_by(|(a, ..), (b, ..)| a.cmp(b));
    for (id, at, sheet) in boxes {
        write_box(lists, first, sheet, &id, at, project);
    }
}

/// `at` is the upper left corner.
fn write_box(lists: &mut Lists, first: &Sheet, sheet: &Sheet, id: &str, at: Point, project: &str) {
    lists.list("sheet", |lists| {
        lists.placed("at", at);
        lists.list("size", |lists| lists.size(SIZE));
        lists.flag("exclude_from_sim", false);
        lists.flag("in_bom", true);
        lists.flag("on_board", true);
        lists.flag("dnp", false);
        lists.flag("fields_autoplaced", true);
        lists.stroke(Length::from_nm(152_400), "solid");
        lists.list("fill", |lists| lists.list("color", |lists| (0..4).for_each(|_| lists.count(0))));
        lists.id(id);
        let below = at - Point::nm(0, SIZE.height.nm() + FILE_BELOW);
        lists.page_field("Sheetname", &sheet.name, &label(at + Point::nm(0, NAME_ABOVE), Vertical::Bottom));
        lists.page_field("Sheetfile", &sheet.file, &label(below, Vertical::Top));
        lists.list("instances", |lists| {
            lists.list("project", |lists| {
                lists.text(project);
                lists.list("path", |lists| {
                    lists.text(&first.path);
                    lists.named("page", &sheet.number.to_string());
                });
            });
        });
    });
}

fn label(at: Point, vertical: Vertical) -> TextPlace {
    let style = TextStyle { horizontal: Horizontal::Left, vertical, ..HIDDEN.style };
    TextPlace { at, style, hidden: false, ..HIDDEN }
}
