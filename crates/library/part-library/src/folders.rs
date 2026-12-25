use std::{fs, io, path::PathBuf};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::KicadShapes;

/// Where the app keeps its settings, in the folder of this user's settings.
const APP: &str = "org.allsmith.desktop";
const SETTINGS_FILE: &str = "settings.json";

/// The folders outside every project that the user can choose in the app's settings (A148, A149).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default)]
#[ts(export, rename = "LibraryFolders")]
pub struct Folders {
    /// The user's own library. Without a choice it is `allsmith\library` in their documents.
    pub library: Option<PathBuf>,
    /// KiCad's 3D shapes. Without a choice they are looked for where KiCad's installer puts them.
    pub shapes: Option<PathBuf>,
}

/// Of the app's settings, the part that concerns programs without a window.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Settings {
    folders: Folders,
}

impl Folders {
    /// The ones that the user has chosen in the app. Without readable settings they are where they always are.
    pub fn chosen() -> Self {
        let Some(file) = dirs::config_dir().map(|folder| folder.join(APP).join(SETTINGS_FILE)) else {
            return Self::default();
        };
        match fs::read(&file).and_then(|bytes| Ok(serde_json::from_slice::<Settings>(&bytes)?)) {
            Ok(settings) => settings.folders,
            Err(cause) => {
                if cause.kind() != io::ErrorKind::NotFound {
                    tracing::warn!(%cause, "the app's settings cannot be read, so its folders are the usual ones");
                }
                Self::default()
            }
        }
    }

    /// Nowhere if the user has no folder for documents.
    pub(crate) fn library(&self) -> Option<PathBuf> {
        let usual = || Some(dirs::document_dir()?.join("allsmith").join("library"));
        self.library.clone().or_else(usual)
    }

    pub(crate) fn shapes(&self) -> KicadShapes {
        self.shapes.clone().map_or_else(KicadShapes::installed, KicadShapes::from_folder)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folders_are_read_from_the_settings_of_the_app() {
        let app: serde_json::Value =
            serde_json::from_str(include_str!("../../../../apps/desktop/src-tauri/tauri.conf.json")).unwrap();
        assert_eq!(app["identifier"], APP);
        let read = |text: &str| serde_json::from_str::<Settings>(text).unwrap().folders;
        let chosen = Folders { library: Some("D:/Parts".into()), shapes: None };
        assert_eq!(read(r#"{ "theme": "dark", "folders": { "library": "D:/Parts" } }"#), chosen);
        assert_eq!(read(r#"{ "theme": "dark", "recent": [] }"#), Folders::default(), "settings of version 0.1.0");
    }

    #[test]
    fn what_the_user_has_not_chosen_is_where_it_always_is() {
        let chosen = Folders { library: Some("D:/Parts".into()), shapes: None };
        assert_eq!(chosen.library(), Some("D:/Parts".into()));
        assert!(Folders::default().library().is_none_or(|folder| folder.ends_with("allsmith/library")));
    }
}
