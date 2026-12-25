//! The file of one page.

use std::collections::BTreeMap;

use allsmith_electronics_model::{Page, PageText, Point, TextPlace, Turn};

use super::{boxes::write_boxes, connections::Connections, sheet::Sheet, standing::Standing};
use crate::{
    left_out::LeftOuts,
    version::SCHEMATICS,
    write::{grid::Grid, header, list::Lists, names::Names, symbol::SymbolBody, words},
};

/// `sheets` are all of the circuit, and `standing` and `dots` what is on this one.
pub(super) fn write(
    sheet: &Sheet,
    sheets: &[Sheet],
    standing: &[&Standing],
    dots: &[Point],
    names: &Names,
) -> (String, LeftOuts) {
    let connections = Connections::new(sheet.page, standing, dots);
    let mut losses = LeftOuts::default();
    sheet.note_losses(&mut losses);
    connections.note_losses(&mut losses, &sheet.file);
    let (text, left_out) = Lists::write(&sheet.file, "kicad_sch", sheet.grid(), |lists| {
        header(lists, &SCHEMATICS);
        lists.id(&sheet.file_id);
        sheet.write_paper(lists);
        lists.list("lib_symbols", |lists| write_copies(lists, standing, names));
        write_texts(lists, sheet.page);
        connections.write(lists, sheet.page, names);
        let mut standing = standing.to_vec();
        standing.sort_by(|a, b| a.id.cmp(&b.id));
        standing.iter().for_each(|symbol| symbol.write(lists, sheet, names));
        if sheet.is_first() {
            write_boxes(lists, sheets, &names.project);
            lists.list("sheet_instances", |lists| {
                lists.list("path", |lists| {
                    lists.text("/");
                    lists.named("page", &sheet.number.to_string());
                });
            });
            lists.flag("embedded_fonts", false);
        }
    });
    losses.append(&left_out);
    (text, losses)
}

/// KiCad draws a page with the copies in its own file, not with those in the library.
fn write_copies(lists: &mut Lists, standing: &[&Standing], names: &Names) {
    let used: BTreeMap<String, &Standing> = standing.iter().map(|one| (names.symbol(one.symbol.id), *one)).collect();
    // What KiCad cannot hold is listed for the library.
    lists.quietly(|lists| {
        for (called, Standing { symbol, .. }) in used {
            let keywords = words(lists, symbol.source.as_ref(), "");
            let name = names.symbol_in_library(symbol.id);
            lists.within(Grid::SYMBOL, |lists| {
                SymbolBody { symbol, name, keywords: &keywords }.write(lists, &called);
            });
        }
    });
}

fn write_texts(lists: &mut Lists, page: &Page) {
    let mut texts: Vec<(String, &PageText)> = page.texts.iter().map(|text| (text.id.to_string(), &**text)).collect();
    texts.sort_by(|(a, _), (b, _)| a.cmp(b));
    for (id, text) in texts {
        if text.place.hidden {
            lists.leave_out("hidden texts on pages");
            continue;
        }
        let place = in_quarters(&text.place);
        if place.angle != text.place.angle {
            lists.leave_out("angles of texts on pages that are no quarter turns");
        }
        lists.list("text", |lists| {
            lists.shown(&text.text, &[]);
            lists.flag("exclude_from_sim", false);
            let place = if place.angle.is_on_its_head() { place.turned_around() } else { place };
            lists.text_place(&place);
            lists.page_effects(&place.style);
            lists.id(&id);
        });
    }
}

/// KiCad turns texts on pages in nothing else.
fn in_quarters(place: &TextPlace) -> TextPlace {
    let turn = match place.angle.degrees() {
        45.0..135.0 => Turn::Quarter,
        135.0..225.0 => Turn::Half,
        225.0..315.0 => Turn::ThreeQuarters,
        _ => Turn::None,
    };
    TextPlace { angle: turn.into(), ..*place }
}
