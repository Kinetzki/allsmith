//! The words by which KiCad's files call one of several kinds, for both directions.

use allsmith_electronics_model::{AreaJoin, Forbidden, PadKind, PinKind, PinShape, SymbolFill};

pub(crate) trait Kind: Copy + 'static {
    const ALL: &'static [Self];

    fn word(self) -> &'static str;

    /// None for a word that KiCad writes for none of them.
    fn called(word: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|kind| kind.word() == word)
    }
}

impl Kind for PadKind {
    const ALL: &'static [Self] = &[Self::Surface, Self::Through, Self::Contact, Self::Hole];

    fn word(self) -> &'static str {
        match self {
            Self::Surface => "smd",
            Self::Through => "thru_hole",
            Self::Contact => "connect",
            Self::Hole => "np_thru_hole",
        }
    }
}

/// As pads name it. Areas have other words for the same.
impl Kind for AreaJoin {
    const ALL: &'static [Self] = &[Self::None, Self::Spokes, Self::Solid, Self::SpokesForHoles];

    fn word(self) -> &'static str {
        match self {
            Self::None => "0",
            Self::Spokes => "1",
            Self::Solid => "2",
            Self::SpokesForHoles => "3",
        }
    }
}

impl Kind for PinKind {
    const ALL: &'static [Self] = &[
        Self::Input,
        Self::Output,
        Self::Bidirectional,
        Self::TriState,
        Self::Passive,
        Self::Free,
        Self::Unspecified,
        Self::PowerInput,
        Self::PowerOutput,
        Self::OpenCollector,
        Self::OpenEmitter,
        Self::NotConnected,
    ];

    fn word(self) -> &'static str {
        match self {
            Self::Input => "input",
            Self::Output => "output",
            Self::Bidirectional => "bidirectional",
            Self::TriState => "tri_state",
            Self::Passive => "passive",
            Self::Free => "free",
            Self::Unspecified => "unspecified",
            Self::PowerInput => "power_in",
            Self::PowerOutput => "power_out",
            Self::OpenCollector => "open_collector",
            Self::OpenEmitter => "open_emitter",
            Self::NotConnected => "no_connect",
        }
    }
}

impl Kind for PinShape {
    const ALL: &'static [Self] = &[
        Self::Line,
        Self::Inverted,
        Self::Clock,
        Self::InvertedClock,
        Self::InputLow,
        Self::ClockLow,
        Self::OutputLow,
        Self::EdgeClockHigh,
        Self::NonLogic,
    ];

    fn word(self) -> &'static str {
        match self {
            Self::Line => "line",
            Self::Inverted => "inverted",
            Self::Clock => "clock",
            Self::InvertedClock => "inverted_clock",
            Self::InputLow => "input_low",
            Self::ClockLow => "clock_low",
            Self::OutputLow => "output_low",
            Self::EdgeClockHigh => "edge_clock_high",
            Self::NonLogic => "non_logic",
        }
    }
}

impl Kind for SymbolFill {
    const ALL: &'static [Self] = &[Self::None, Self::Solid, Self::Body];

    fn word(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Solid => "outline",
            Self::Body => "background",
        }
    }
}

/// What a keep-out area can forbid, under KiCad's names and in its order.
pub(crate) fn bans(forbids: &mut Forbidden) -> [(&'static str, &mut bool); 5] {
    [
        ("tracks", &mut forbids.tracks),
        ("vias", &mut forbids.vias),
        ("pads", &mut forbids.pads),
        ("copperpour", &mut forbids.areas),
        ("footprints", &mut forbids.components),
    ]
}

/// For one of them, that it is forbidden or not.
pub(crate) const NOT_ALLOWED: &str = "not_allowed";
pub(crate) const ALLOWED: &str = "allowed";
