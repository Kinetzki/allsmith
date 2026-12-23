/// Import libraries the C++ sources use directly.
pub const LINKED: &[&str] = &[
    "TKernel",
    "TKMath",
    "TKG2d",
    "TKG3d",
    "TKGeomBase",
    "TKBRep",
    "TKGeomAlgo",
    "TKTopAlgo",
    "TKPrim",
    "TKShHealing",
    "TKBO",
    "TKBool",
    "TKFillet",
    "TKOffset",
    "TKMesh",
    "TKHLR",
    "TKLCAF",
    "TKXCAF",
    "TKXSBase",
    "TKDESTEP",
];

/// What the linked libraries load in turn. STEP pulls in the viewer libraries through TKXCAF,
/// and those need the image and video ones. The Visual C++ runtime is expected on the system.
pub const LOADED: &[&str] = &[
    "TKCAF",
    "TKCDF",
    "TKDE",
    "TKService",
    "TKV3d",
    "TKVCAF",
    "avcodec-57",
    "avformat-57",
    "avutil-55",
    "swscale-4",
    "FreeImage",
    "freetype",
    "jemalloc",
    "openvr_api",
    "tbb12",
];

pub const THIRD_PARTY_FOLDERS: &[&str] = &[
    "ffmpeg-3.3.4-64/bin",
    "freeimage-3.18.0-x64/bin",
    "freetype-2.13.3-x64/bin",
    "jemalloc-vc14-64/bin",
    "openvr-1.14.15-64/bin/win64",
    "tbb-2021.13.0-x64/bin",
];
