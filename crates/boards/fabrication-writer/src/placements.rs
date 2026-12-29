use allsmith_csv_table as csv;
use allsmith_electronics_model::Side;
use allsmith_electronics_state::PlacedFootprint;

use crate::{numbers::mm, package::File, references::reading_order};

/// Where a machine puts which component, with the columns and the order of KiCad's list: first the back, then the
/// front.
pub fn file(footprints: &[&PlacedFootprint]) -> File {
    let is_listed = |footprint: &&&PlacedFootprint| footprint.is_fitted && footprint.presence.in_placement;
    let mut listed: Vec<_> = footprints.iter().filter(is_listed).collect();
    listed.sort_by_cached_key(|footprint| (footprint.side == Side::Front, reading_order(&footprint.reference)));
    let rows = listed.into_iter().map(|footprint| {
        let own = &footprint.footprint;
        let package = own.source.as_ref().map_or(&own.name, |source| &source.name);
        // Between -180 and 180 degrees.
        let angle = footprint.angle.degrees();
        let angle = if angle > 180.0 { angle - 360.0 } else { angle };
        csv::row(&[
            csv::text(&footprint.reference),
            csv::text(&footprint.value),
            csv::text(package),
            mm(footprint.at.x),
            mm(footprint.at.y),
            format!("{angle:.6}"),
            match footprint.side {
                Side::Front => "top".to_owned(),
                Side::Back => "bottom".to_owned(),
            },
        ])
    });
    let head = csv::row(&["Ref", "Val", "Package", "PosX", "PosY", "Rot", "Side"].map(str::to_owned));
    File { name: "positions.csv".to_owned(), content: [head].into_iter().chain(rows).collect(), shows: None }
}
