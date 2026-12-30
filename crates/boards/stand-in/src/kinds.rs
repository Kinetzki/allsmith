//! What the library of a footprint says about the part.

use allsmith_electronics_model::{Footprint, Length};

const BLACK: [u8; 3] = [38, 38, 37];
const LIGHT: [u8; 3] = [224, 222, 204];
const GREEN: [u8; 3] = [41, 107, 61];

/// Libraries of things that are only copper, printing or holes. Real parts among them name a 3D shape.
const NO_PARTS: [&str; 5] = ["Fiducial", "NetTie", "RF_Antenna", "Symbol", "TestPoint"];

/// Whether something stands on the board for it (A573).
pub fn is_part(footprint: &Footprint) -> bool {
    let is_flat = !footprint.net_ties.is_empty() || NO_PARTS.contains(&library(footprint));
    !is_flat || !footprint.models.is_empty()
}

/// Of the body (A574).
pub fn color(footprint: &Footprint) -> [u8; 3] {
    match group(library(footprint)) {
        "Connector" => LIGHT,
        "TerminalBlock" => GREEN,
        _ => BLACK,
    }
}

/// How high KiCad's 3D shapes of the same library and direction are, otherwise those of its group.
pub fn usual_height(footprint: &Footprint) -> Option<Length> {
    let library = library(footprint);
    let direction = direction(&footprint.source.as_ref()?.name);
    let is_known = |height: &f64| *height > 0.0;
    let known = |name: &str| HEIGHTS.iter().find(|(kind, _)| *kind == name).map(|(_, heights)| heights);
    let in_direction = |name: &str| known(name).map(|heights| heights[direction]).filter(is_known);
    let of_group = || in_direction(group(library)).or_else(|| known(group(library))?.iter().copied().find(is_known));
    Length::try_from(in_direction(library).or_else(of_group)?).ok()
}

fn library(footprint: &Footprint) -> &str {
    footprint.source.as_ref().map_or("", |source| &source.library)
}

/// All libraries that begin with the same word are a group, such as `Connector_JST` and `Connector_USB`.
fn group(library: &str) -> &str {
    library.split('_').next().unwrap_or(library)
}

/// The place in a row of `HEIGHTS`.
fn direction(name: &str) -> usize {
    let name = name.to_ascii_lowercase();
    if name.contains("horizontal") || name.contains("angled") {
        1
    } else if name.contains("vertical") {
        2
    } else {
        0
    }
}

/// For libraries and groups, the median of how many millimetres KiCad's 3D shapes reach above the board: of those that
/// name no direction, those that lie, and those that stand. It is 0 where KiCad has none.
const HEIGHTS: [(&str, [f64; 3]); 111] = [
    ("Battery", [8.6, 0.0, 0.0]),
    ("Button", [2.6, 7.0, 0.0]),
    ("Button_Switch_SMD", [2.5, 0.0, 0.0]),
    ("Button_Switch_THT", [5.2, 7.0, 0.0]),
    ("Buzzer", [7.0, 0.0, 0.0]),
    ("Capacitor", [9.9, 13.0, 0.0]),
    ("Capacitor_SMD", [5.4, 0.0, 0.0]),
    ("Capacitor_THT", [10.0, 13.0, 0.0]),
    ("Capacitor_Tantalum_SMD", [1.9, 0.0, 0.0]),
    ("Connector", [6.3, 4.2, 5.6]),
    ("Connector_AMASS", [0.0, 0.0, 16.0]),
    ("Connector_Audio", [0.0, 5.0, 0.0]),
    ("Connector_BarrelJack", [0.0, 9.8, 0.0]),
    ("Connector_Card", [1.6, 0.0, 0.0]),
    ("Connector_Coaxial", [5.7, 7.4, 9.2]),
    ("Connector_DIN", [0.0, 9.3, 0.0]),
    ("Connector_Dsub", [0.0, 12.0, 11.0]),
    ("Connector_FFC-FPC", [0.0, 2.6, 0.0]),
    ("Connector_IDC", [0.0, 9.1, 9.1]),
    ("Connector_JST", [0.0, 4.8, 6.0]),
    ("Connector_Molex", [0.0, 3.4, 6.4]),
    ("Connector_Phoenix_GMSTB", [0.0, 8.6, 12.0]),
    ("Connector_Phoenix_MC", [0.0, 7.5, 9.2]),
    ("Connector_Phoenix_MC_HighVoltage", [0.0, 7.5, 9.2]),
    ("Connector_Phoenix_MSTB", [0.0, 8.6, 12.0]),
    ("Connector_Phoenix_SPT", [0.0, 14.0, 19.0]),
    ("Connector_Pin", [5.5, 0.0, 0.0]),
    ("Connector_PinHeader_1.00mm", [0.0, 1.8, 4.0]),
    ("Connector_PinHeader_1.27mm", [0.0, 2.8, 4.0]),
    ("Connector_PinHeader_2.00mm", [0.0, 3.0, 6.0]),
    ("Connector_PinHeader_2.54mm", [0.0, 3.8, 9.3]),
    ("Connector_PinSocket_1.00mm", [0.0, 0.0, 2.2]),
    ("Connector_PinSocket_1.27mm", [0.0, 3.1, 4.5]),
    ("Connector_PinSocket_2.00mm", [0.0, 3.0, 4.5]),
    ("Connector_PinSocket_2.54mm", [0.0, 3.8, 7.5]),
    ("Connector_RJ", [15.0, 15.0, 0.0]),
    ("Connector_SATA_SAS", [0.0, 5.4, 0.0]),
    ("Connector_Samtec", [0.0, 0.0, 6.0]),
    ("Connector_Samtec_HPM_THT", [10.0, 0.0, 0.0]),
    ("Connector_Stocko", [0.0, 0.0, 14.0]),
    ("Connector_TE-Connectivity", [0.0, 5.0, 6.0]),
    ("Connector_USB", [3.3, 3.3, 7.2]),
    ("Connector_Video", [2.9, 6.2, 16.0]),
    ("Connector_Wuerth", [0.0, 0.0, 5.0]),
    ("Converter", [11.0, 8.6, 17.0]),
    ("Converter_ACDC", [19.0, 0.0, 0.0]),
    ("Converter_DCDC", [10.0, 8.6, 17.0]),
    ("Crystal", [1.1, 3.4, 8.9]),
    ("Diode", [2.1, 4.1, 9.1]),
    ("Diode_SMD", [1.0, 0.0, 0.0]),
    ("Diode_THT", [6.9, 4.1, 9.1]),
    ("Display", [6.2, 0.0, 0.0]),
    ("Ferrite", [14.0, 0.0, 0.0]),
    ("Filter", [0.94, 0.0, 0.0]),
    ("Fuse", [7.6, 12.0, 35.0]),
    ("Heatsink", [38.0, 0.0, 0.0]),
    ("Inductor", [3.8, 5.9, 19.0]),
    ("Inductor_SMD", [3.0, 0.0, 0.0]),
    ("Inductor_THT", [13.0, 5.9, 19.0]),
    ("LED", [8.3, 5.5, 0.0]),
    ("LED_SMD", [1.5, 0.6, 0.0]),
    ("LED_THT", [11.0, 5.8, 0.0]),
    ("Module", [3.3, 0.0, 0.0]),
    ("Mounting", [4.0, 5.0, 0.0]),
    ("OptoDevice", [6.9, 7.7, 4.0]),
    ("Oscillator", [1.8, 0.0, 0.0]),
    ("Package", [1.2, 3.8, 21.0]),
    ("Package_BGA", [1.1, 0.0, 0.0]),
    ("Package_CSP", [0.6, 0.0, 0.0]),
    ("Package_DFN_QFN", [0.78, 0.0, 0.0]),
    ("Package_DIP", [3.7, 0.0, 0.0]),
    ("Package_DirectFET", [0.65, 0.0, 0.0]),
    ("Package_LCC", [1.4, 0.0, 0.0]),
    ("Package_LGA", [0.8, 0.0, 0.0]),
    ("Package_QFP", [1.5, 0.0, 0.0]),
    ("Package_SIP", [23.0, 5.6, 0.0]),
    ("Package_SO", [1.2, 0.0, 0.0]),
    ("Package_SON", [0.77, 0.0, 0.0]),
    ("Package_TO_SOT_SMD", [1.1, 0.0, 0.0]),
    ("Package_TO_SOT_THT", [10.0, 3.8, 21.0]),
    ("Potentiometer", [0.0, 7.6, 8.3]),
    ("Potentiometer_SMD", [0.0, 0.0, 2.5]),
    ("Potentiometer_THT", [0.0, 7.6, 9.7]),
    ("RF", [2.3, 0.0, 0.0]),
    ("RF_Antenna", [1.2, 0.0, 0.0]),
    ("RF_Converter", [0.81, 0.0, 0.0]),
    ("RF_GSM", [2.2, 0.0, 0.0]),
    ("RF_Module", [3.1, 0.0, 0.0]),
    ("Relay", [10.0, 5.0, 15.0]),
    ("Relay_SMD", [9.3, 0.0, 0.0]),
    ("Relay_THT", [12.0, 5.0, 15.0]),
    ("Resistor", [5.3, 2.2, 18.0]),
    ("Resistor_SMD", [0.5, 0.0, 0.0]),
    ("Resistor_THT", [8.7, 2.2, 18.0]),
    ("Sensor", [2.1, 0.0, 0.0]),
    ("Sensor_Audio", [1.2, 0.0, 0.0]),
    ("Sensor_Current", [16.0, 0.0, 0.0]),
    ("Sensor_Distance", [1.6, 0.0, 0.0]),
    ("Sensor_Humidity", [0.8, 0.0, 0.0]),
    ("Sensor_Voltage", [16.0, 0.0, 0.0]),
    ("TerminalBlock", [13.0, 11.0, 0.0]),
    ("TerminalBlock_Altech", [13.0, 0.0, 0.0]),
    ("TerminalBlock_Ningbo-Kagnex", [16.0, 0.0, 0.0]),
    ("TerminalBlock_Phoenix", [0.0, 11.0, 0.0]),
    ("TerminalBlock_Wuerth", [7.0, 0.0, 0.0]),
    ("TestPoint", [4.0, 0.0, 0.0]),
    ("Transformer", [34.0, 0.0, 0.0]),
    ("Transformer_SMD", [8.6, 0.0, 0.0]),
    ("Transistor", [12.0, 0.0, 0.0]),
    ("Valve", [42.0, 0.0, 0.0]),
    ("Varistor", [6.0, 0.0, 0.0]),
];
