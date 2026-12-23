//! Sheets that cannot be encoded give an error, never a broken file.

use allsmith_drawing_exporter::{EncodeError, to_dxf, to_pdf};
use allsmith_sheet_model::ViewOutcome;

use crate::sheets::*;

#[test]
fn invalid_sheet_sizes_are_refused() {
    for (width, height, scale) in [(0.0, 297.0, 1.0), (420.0, -1.0, 1.0), (f64::NAN, 297.0, 1.0), (420.0, 297.0, 0.0)] {
        let mut sheet = empty_sheet();
        (sheet.sheet.width, sheet.sheet.height, sheet.sheet.scale) = (width, height, scale);
        let message = "the sheet could not be encoded: the sheet's width, height and scale must be above 0";
        assert_eq!(to_pdf(&sheet).unwrap_err().to_string(), message);
        assert_eq!(to_dxf(&sheet).unwrap_err().to_string(), message);
    }
}

#[test]
fn a_page_beyond_the_pdf_limit_is_refused_only_as_pdf() {
    let mut sheet = empty_sheet();
    sheet.sheet.width = 6000.0;
    let error = to_pdf(&sheet).unwrap_err();
    assert!(matches!(error, EncodeError::PageTooLarge { .. }), "{error}");
    let advice = "a PDF page can be at most 5080 mm wide and high; use a smaller sheet or export DXF";
    assert_eq!(error.to_string(), advice);
    to_dxf(&sheet).unwrap();
}

#[test]
fn coordinates_that_are_not_numbers_are_refused() {
    for value in [f64::NAN, f64::INFINITY] {
        let mut sheet = plate_at(1.0);
        let ViewOutcome::Drawn { visible, .. } = &mut sheet.views[0].outcome else { unreachable!() };
        visible[0][1][0] = value;
        assert!(to_pdf(&sheet).is_err());
        assert!(to_dxf(&sheet).is_err());
    }
}
