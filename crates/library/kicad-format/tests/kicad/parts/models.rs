//! T-KICAD-11: a footprint may name any file as its 3D shape. Only those in KiCad's folder are taken over.

use crate::parts::support::{footprint, summary};

fn model(path: &str) -> String {
    format!("(model \"{path}\" (offset (xyz 0 0 0)) (scale (xyz 1 1 1)) (rotate (xyz 0 0 0)))")
}

#[test]
fn t_kicad_11_a_shape_in_kicads_folder_is_known_by_its_place_there() {
    let paths = [
        "${KICAD10_3DMODEL_DIR}/R.3dshapes/R_0603.step",
        "${KICAD9_3DMODEL_DIR}/R.3dshapes/R_0603.step",
        "${KICAD8_3DMODEL_DIR}/R.3dshapes/R_0603.step",
        "${KICAD6_3DMODEL_DIR}/R.3dshapes/R_0603.step",
        "${KISYS3DMOD}/R.3dshapes/R_0603.step",
        "$(KISYS3DMOD)/R.3dshapes/R_0603.step",
        r"${KICAD10_3DMODEL_DIR}\\R.3dshapes\\R_0603.step",
        "R.3dshapes/R_0603.step",
    ];
    for path in paths {
        let reading = footprint(&model(path));
        let files: Vec<&str> = reading.item.part.models.iter().map(|model| model.file.as_str()).collect();
        assert_eq!(files, ["R.3dshapes/R_0603.step"], "{path}");
        assert_eq!(reading.left_out, []);
    }
}

#[test]
fn t_kicad_11_a_shape_from_elsewhere_is_listed_and_not_taken_over() {
    let paths = [
        "${KICAD10_3DMODEL_DIR}/../secret.step",
        "${KICAD10_3DMODEL_DIR}/a/../../secret.step",
        r"${KICAD10_3DMODEL_DIR}\\..\\secret.step",
        "${KICAD10_3DMODEL_DIR}/.. /secret.step",
        "${KICAD10_3DMODEL_DIR}/./shape.step",
        "${KICAD10_3DMODEL_DIR}/C:/secret.step",
        "${KICAD10_3DMODEL_DIR}/shape.step:stream",
        "${KICAD10_3DMODEL_DIR}/${HOME}/shape.step",
        "${KICAD10_3DMODEL_DIR}shape.step",
        "${KICAD10_3DMODEL_DIR}",
        "../secret.step",
        "/etc/shape.step",
        "C:/shapes/shape.step",
        r"C:\\shapes\\shape.step",
        "C:shape.step",
        r"\\\\server\\share\\shape.step",
        "//server/share/shape.step",
        "${KIPRJMOD}/shape.step",
        "${HOME}/shape.step",
        "${KICAD_USER_3DMODEL_DIR}/shape.step",
        "kicad-embed://shape.step",
        ":ALIAS:shape.step",
        "",
    ];
    for path in paths {
        let reading = footprint(&model(path));
        assert_eq!(reading.item.part.models, [], "{path}");
        assert_eq!(summary(&reading.left_out), [("3D shapes from elsewhere", 1, 2)], "{path}");
    }
}
