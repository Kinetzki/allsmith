//! The pages, as sheets of KiCad. All further ones stand on the first, because KiCad compares a board with nothing but
//! the first sheet and those within it.

use allsmith_electronics_model::{Circuit, Page, Size, limits::MAX_PAGE};

use crate::{
    escapes,
    left_out::LeftOuts,
    schematic::{MIN_SIDE, paper_of, upper_edge},
    write::{
        file_names::{Taken, file_name},
        grid::Grid,
        ids::derived,
        list::Lists,
    },
};

/// For a page that is called nothing that a file can be called.
const NAMELESS_PAGE: &str = "Page";

pub(in crate::write) struct Sheet<'a> {
    pub page: &'a Page,
    /// As it stands in the files.
    pub name: String,
    pub file: String,
    /// The id of its file.
    pub file_id: String,
    /// The ids of the sheets that lead to it, such as `/1a2b…/3c4d…`.
    pub path: String,
    /// The same without the first one, as boards have it.
    pub path_on_board: String,
    /// The names on that way for people, such as `/` and `/Power/`.
    pub names: String,
    /// Counted from 1.
    pub number: u32,
}

pub(super) fn sheets<'a>(circuit: &'a Circuit, project: &str) -> Vec<Sheet<'a>> {
    let mut taken = Taken::default();
    let mut sheets: Vec<Sheet> = Vec::with_capacity(circuit.pages.len());
    for (number, page) in (1..).zip(&circuit.pages) {
        let id = page.id.to_string();
        let name = escapes::written_field(&page.name);
        sheets.push(match sheets.first() {
            None => Sheet {
                page,
                name,
                file: format!("{}.kicad_sch", taken.free(project.to_owned())),
                path: format!("/{id}"),
                file_id: id,
                path_on_board: String::new(),
                names: "/".to_owned(),
                number,
            },
            Some(first) => Sheet {
                page,
                name,
                file: format!("{}.kicad_sch", taken.free(file_name(&page.name, NAMELESS_PAGE))),
                path: format!("{}/{id}", first.path),
                path_on_board: format!("/{id}"),
                file_id: derived(&format!("{id}:file")),
                names: format!("/{}/", page.name),
                number,
            },
        });
    }
    sheets
}

impl Sheet<'_> {
    pub fn is_first(&self) -> bool {
        self.number == 1
    }

    pub fn id(&self) -> String {
        self.page.id.to_string()
    }

    pub fn grid(&self) -> Grid {
        Grid::page(upper_edge(self.size().height))
    }

    /// The nearest one that KiCad allows.
    pub fn size(&self) -> Size {
        let side = |length| Grid::SYMBOL.length(length).clamp(MIN_SIDE, MAX_PAGE);
        Size::new(side(self.page.size.width), side(self.page.size.height))
    }

    pub fn note_losses(&self, left_out: &mut LeftOuts) {
        if self.size() != self.page.size {
            left_out.add_unwritten("sizes of pages that KiCad does not allow", &self.file);
        }
    }

    /// `(paper "A4" portrait)` or `(paper "User" 200 150)`
    pub fn write_paper(&self, lists: &mut Lists) {
        let size = self.size();
        lists.list("paper", |lists| match paper_of(size) {
            Some((name, is_upright)) => {
                lists.text(name);
                if is_upright {
                    lists.word("portrait");
                }
            }
            None => {
                lists.text("User");
                lists.size(size);
            }
        });
    }
}
