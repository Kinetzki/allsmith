//! Pages, and what is drawn on them.

use allsmith_doc_model::DocError;
use allsmith_electronics_model::{
    CircuitEdit, Horizontal, Label, LabelId, Length, MarkId, NetName, PageId, PageText, Point, Size, Supply, SupplyId,
    TextPlace, TextStyle, Wire, WireId,
};

use super::{Draft, items};
use crate::{
    DraftError, NewLabel, NewSupply, NewText, Parts,
    error::{invalid, renamed},
    placing::new_page,
};

impl<P: Parts> Draft<'_, P> {
    pub(super) fn add_page(&mut self, path: &str, name: Option<&str>, size: Option<Size>) -> Result<(), DocError> {
        let mut page = new_page(&self.editor.circuit().pages);
        page.name = name.map_or(page.name, |name| name.trim().to_owned());
        page.size = size.unwrap_or(page.size);
        self.edit(CircuitEdit::AddPage { page }).map_err(|error| in_step(error, path, "page."))
    }

    pub(super) fn change_page(
        &mut self,
        path: &str,
        id: PageId,
        name: Option<&str>,
        size: Option<Size>,
    ) -> Result<(), DocError> {
        let page = self.page(path, id)?;
        let name = name.map_or(page.name.as_str(), str::trim).to_owned();
        let size = size.unwrap_or(page.size);
        if name == page.name && size == page.size {
            return Ok(());
        }
        self.edit(CircuitEdit::SetPage { page: id, name, size }).map_err(|error| in_step(error, path, ""))
    }

    pub(super) fn add_wires(&mut self, path: &str, page: PageId, runs: &[Vec<Point>]) -> Result<(), DocError> {
        self.page(path, page)?;
        let (mut wires, mut origins) = (Vec::new(), Vec::new());
        for ((run_path, run), index) in items(format!("{path}.wires"), runs)?.zip(0..) {
            let pieces = run.windows(2).zip(0..).filter(|(ends, _)| ends[0] != ends[1]);
            let before = wires.len();
            for (ends, start) in pieces {
                wires.push(Wire { id: WireId::new(), from: ends[0], to: ends[1] });
                origins.push((index, start));
            }
            if wires.len() == before {
                return Err(invalid(run_path, "must lead from one point to another"));
            }
        }
        let edit = CircuitEdit::Draw { page, wires, labels: vec![], supplies: vec![], texts: vec![] };
        let point_of = |field: &str| {
            let (piece, end) = field.strip_prefix("wires[")?.split_once("].")?;
            let (run, start): (usize, usize) = *origins.get(piece.parse::<usize>().ok()?)?;
            Some(format!("wires[{run}][{}]", start + usize::from(end == "to")))
        };
        let in_run = |field: &str| format!("{path}.{}", point_of(field).as_deref().unwrap_or(field));
        self.edit(edit).map_err(|error| renamed(error, in_run))
    }

    pub(super) fn add_labels(
        &mut self,
        path: &str,
        page: PageId,
        labels: &[NewLabel],
    ) -> Result<(), DraftError<P::Error>> {
        self.page(path, page)?;
        for (path, label) in items(format!("{path}.labels"), labels)? {
            self.write_down(&format!("{path}.net"), &label.net)?;
        }
        let labels = labels.iter().map(|NewLabel { net, at, turn }| {
            let id = LabelId::new();
            Label { id, net: net.clone(), at: *at, turn: *turn }
        });
        let labels = labels.collect();
        let edit = CircuitEdit::Draw { page, wires: vec![], labels, supplies: vec![], texts: vec![] };
        Ok(self.edit(edit).map_err(|error| in_step(error, path, ""))?)
    }

    pub(super) fn add_supplies(
        &mut self,
        path: &str,
        page: PageId,
        new: &[NewSupply],
    ) -> Result<(), DraftError<P::Error>> {
        self.page(path, page)?;
        let mut supplies = Vec::new();
        for (path, NewSupply { symbol, net, at, turn, mirrored }) in items(format!("{path}.supplies"), new)? {
            let symbol = self.copies.symbol(symbol).map_err(DraftError::Parts)?;
            let net = net.clone().unwrap_or_else(|| NetName::new(&symbol.value));
            self.write_down(&format!("{path}.net"), &net)?;
            let (id, symbol) = (SupplyId::new(), symbol.id);
            supplies.push(Supply { id, symbol, net, at: *at, turn: *turn, mirrored: *mirrored });
        }
        let edit = CircuitEdit::Draw { page, wires: vec![], labels: vec![], supplies, texts: vec![] };
        Ok(self.edit(edit).map_err(|error| in_step(error, path, ""))?)
    }

    pub(super) fn add_texts(&mut self, path: &str, page: PageId, new: &[NewText]) -> Result<(), DocError> {
        self.page(path, page)?;
        let texts = items(format!("{path}.texts"), new)?.map(|(_, text)| page_text(text)).collect();
        let edit = CircuitEdit::Draw { page, wires: vec![], labels: vec![], supplies: vec![], texts };
        let in_text = |field: &str| {
            // The place and the style are not in the words of the step.
            let (item, field) = field.split_once('.').unwrap_or((field, ""));
            format!("{path}.{item}.{}", field.rsplit('.').next().unwrap_or(field))
        };
        self.edit(edit).map_err(|error| renamed(error, in_text))
    }
}

fn page_text(new: &NewText) -> PageText {
    let size = new.size.unwrap_or(TextStyle::PAGE.size.height);
    // As KiCad does it, since small letters would run together otherwise.
    let pen = TextStyle::PAGE.pen.min(Length::from_nm(size.nm() / 4));
    let style = TextStyle { horizontal: Horizontal::Left, ..TextStyle::plain(size, pen) };
    let place = TextPlace { at: new.at, angle: new.turn.into(), style, hidden: false };
    let place = if place.angle.is_on_its_head() { place.turned_around() } else { place };
    PageText { id: MarkId::new(), text: new.text.clone(), place }
}

fn in_step(error: DocError, path: &str, prefix: &str) -> DocError {
    renamed(error, |field| format!("{path}.{}", field.strip_prefix(prefix).unwrap_or(field)))
}
