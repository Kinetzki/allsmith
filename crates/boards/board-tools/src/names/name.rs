use allsmith_electronics_model::{
    Angle, Bounds, Caption, Frame, Layer, LayerText, Length, Patch, Point, Side, Size, TextPlace, TextStyle,
    reading_order,
};
use allsmith_electronics_state::{BoardItem, BoardState, PlacedFootprint};

/// The smallest letters and the finest lines that makers of boards print so that they can be read (A797).
const LEAST_HEIGHT: Length = Length::from_um(1_000);
const LEAST_PEN: Length = Length::from_um(150);

/// A reference or value that is printed.
pub struct Name<'a> {
    pub of: &'a PlacedFootprint,
    pub caption: Caption,
    pub side: Side,
    /// Where it stands now, seen from the footprint.
    pub own: TextPlace,
    /// The rectangle that it fills there, however small it is.
    pub printed: Patch,
    /// As it is now, or larger where nobody could read that.
    style: TextStyle,
    /// Around its letters in that style, if it began at the origin and read to the right.
    extent: Bounds,
}

/// Somewhere that a name could stand.
pub struct Spot {
    /// Seen from the footprint, as it is saved.
    pub own: TextPlace,
    /// The rectangle that the name fills there on the board.
    pub surface: Patch,
    pub bounds: Bounds,
}

impl<'a> Name<'a> {
    /// All that are printed on this side, in the order in which people read them. Hidden ones are not among them, and
    /// neither are those of components that wait beside the board.
    pub fn all(state: &'a BoardState, side: Side) -> Vec<Self> {
        let mut placed: Vec<_> = state.footprints.iter().filter(|placed| placed.is_placed).collect();
        placed.sort_by_cached_key(|placed| (reading_order(&placed.reference), placed.owner));
        let both = placed.into_iter().flat_map(|placed| Caption::ALL.map(|caption| Self::on(placed, caption, side)));
        both.flatten().collect()
    }

    fn on(of: &'a PlacedFootprint, caption: Caption, side: Side) -> Option<Self> {
        let text = of.caption(caption);
        if text.place.hidden || text.layer != Layer::Print(side) {
            return None;
        }
        let around = |style: TextStyle| {
            let place = TextPlace { at: Point::ORIGIN, angle: Angle::ZERO, style, hidden: false };
            Bounds::around(&LayerText { place, ..text.clone() }.patches(&of.reference, &of.value))
        };
        let printed = filled(around(text.place.style)?, &text.place);
        let style = readable(text.place.style);
        Some(Self { of, caption, side, own: of.caption_place(caption), printed, style, extent: around(style)? })
    }

    pub fn item(&self) -> BoardItem {
        BoardItem::Caption { caption: self.caption, owner: self.of.owner }
    }

    /// How long and how high it is.
    pub fn size(&self) -> [i64; 2] {
        [self.extent.width(), self.extent.height()]
    }

    /// Where it stands now, but as large as it has to be.
    pub fn here(&self) -> Spot {
        self.spot(TextPlace { style: readable(self.own.style), ..self.own })
    }

    /// With its middle at this point of the board.
    pub fn around(&self, middle: Point, angle: Angle) -> Spot {
        let at = middle - Frame::new(Point::ORIGIN, angle).point(self.extent.center());
        let place = TextPlace { at, angle, style: self.style, hidden: false };
        self.spot(place.off_board(&self.of.frame(), self.of.angle))
    }

    /// Goes by the place that is saved. On the board, rounding may put it a nanometre beside the one that was meant.
    fn spot(&self, own: TextPlace) -> Spot {
        let surface = filled(self.extent, &own.on_board(&self.of.frame(), self.of.angle).upright());
        let bounds = surface.bounds().unwrap_or(self.extent);
        Spot { own, surface, bounds }
    }
}

/// The rectangle that a text with this extent fills at this place.
fn filled(extent: Bounds, place: &TextPlace) -> Patch {
    let frame = Frame::new(place.at, place.angle);
    Patch::polygon(extent.corners().map(|corner| frame.point(corner)).to_vec())
}

/// Letters that have to grow keep their proportions.
fn readable(style: TextStyle) -> TextStyle {
    let Size { width, height } = style.size;
    let grown = height.max(LEAST_HEIGHT);
    let width = Length::from_nm(width.nm() * grown.nm() / height.nm().max(1));
    TextStyle { size: Size::new(width, grown), pen: style.pen.max(LEAST_PEN), ..style }
}
