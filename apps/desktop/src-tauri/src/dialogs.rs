//! System dialogs. Those for files run here so that the web view never names a path itself.

use std::path::PathBuf;

use allsmith_project_store::check_file_name;
use allsmith_session::{ErrorCode, ExportFormat, SessionError};
use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_dialog::{
    DialogExt, FileDialogBuilder, FilePath, MessageDialogBuilder, MessageDialogButtons, MessageDialogKind,
    MessageDialogResult,
};

use crate::{
    settings::FolderKind,
    window::{Answer, MAIN},
};

const FALLBACK_NAME: &str = "untitled";

pub fn pick_project_folder<R: Runtime>(app: &AppHandle<R>) -> Result<Option<PathBuf>, SessionError> {
    let picked = over_main_window(app).set_title("Open a project folder").blocking_pick_folder();
    picked.map(local_path).transpose()
}

pub fn pick_library_folder<R: Runtime>(app: &AppHandle<R>, kind: FolderKind) -> Result<Option<PathBuf>, SessionError> {
    let title = match kind {
        FolderKind::Library => "The folder of your own library",
        FolderKind::Shapes => "KiCad's folder of 3D shapes, called 3dmodels",
        FolderKind::AgentProjects => "The folder in which agents may create and open projects",
    };
    over_main_window(app).set_title(title).blocking_pick_folder().map(local_path).transpose()
}

pub fn pick_new_project_folder<R: Runtime>(app: &AppHandle<R>) -> Result<Option<PathBuf>, SessionError> {
    pick_new_folder(app, "New project: choose a place and a name for its folder", "New project")
}

/// Asks for the place and name of a folder that does not exist yet.
fn pick_new_folder<R: Runtime>(app: &AppHandle<R>, title: &str, name: &str) -> Result<Option<PathBuf>, SessionError> {
    over_main_window(app).set_title(title).set_file_name(name).blocking_save_file().map(local_path).transpose()
}

pub fn pick_step_file<R: Runtime>(app: &AppHandle<R>, title: &str) -> Result<Option<PathBuf>, SessionError> {
    let picked = over_main_window(app).set_title(title).add_filter("STEP", &["step", "stp"]).blocking_pick_file();
    picked.map(local_path).transpose()
}

pub fn pick_dxf_file<R: Runtime>(app: &AppHandle<R>) -> Result<Option<PathBuf>, SessionError> {
    let picked = over_main_window(app)
        .set_title("Insert a DXF file into the sketch")
        .add_filter("DXF", &["dxf"])
        .blocking_pick_file();
    picked.map(local_path).transpose()
}

pub fn pick_kicad_project<R: Runtime>(app: &AppHandle<R>) -> Result<Option<PathBuf>, SessionError> {
    let picked = over_main_window(app)
        .set_title("Open a KiCad project")
        .add_filter("KiCad projects", &["kicad_pro", "kicad_sch", "kicad_pcb"])
        .blocking_pick_file();
    picked.map(local_path).transpose()
}

pub fn pick_kicad_part<R: Runtime>(app: &AppHandle<R>) -> Result<Option<PathBuf>, SessionError> {
    let picked = over_main_window(app)
        .set_title("Import a symbol or footprint of KiCad")
        .add_filter("Symbols and footprints of KiCad", &["kicad_sym", "kicad_mod"])
        .blocking_pick_file();
    picked.map(local_path).transpose()
}

pub fn pick_simulation_models<R: Runtime>(app: &AppHandle<R>) -> Result<Option<PathBuf>, SessionError> {
    let picked = over_main_window(app)
        .set_title("Open a file with simulation models")
        .add_filter(
            "SPICE models",
            &["lib", "mod", "model", "sub", "subckt", "cir", "ckt", "sp", "spi", "spice", "txt"],
        )
        .add_filter("All files", &["*"])
        .blocking_pick_file();
    picked.map(local_path).transpose()
}

/// Asks for a file, or for the folder that some formats need. The dialog itself asks before an existing file is replaced.
pub fn pick_export<R: Runtime>(
    app: &AppHandle<R>,
    name: &str,
    format: ExportFormat,
) -> Result<Option<PathBuf>, SessionError> {
    let name = export_name(&file_stem(name), format);
    let Some((label, extension)) = file_type(format) else {
        let title = match format {
            ExportFormat::Jlcpcb => "Export for JLCPCB: choose a place and a name for the folder",
            _ => "Save as KiCad project: choose a place and a name for its folder",
        };
        return pick_new_folder(app, title, &name);
    };
    let picked = over_main_window(app)
        .set_title(format!("Export {label}"))
        .set_file_name(name)
        .add_filter(label, &[extension])
        .blocking_save_file();
    picked.map(local_path).transpose()
}

/// What the dialogs call files of this format, and their ending. None when it is a folder.
fn file_type(format: ExportFormat) -> Option<(&'static str, &'static str)> {
    Some(match format {
        ExportFormat::Step => ("STEP", "step"),
        ExportFormat::Stl => ("STL", "stl"),
        ExportFormat::Pdf => ("PDF", "pdf"),
        ExportFormat::Dxf => ("DXF", "dxf"),
        ExportFormat::Fabrication => ("factory files", "zip"),
        ExportFormat::Csv => ("CSV", "csv"),
        ExportFormat::Cutting => ("cutting file", "dxf"),
        ExportFormat::ThreeMf => ("3MF", "3mf"),
        ExportFormat::Jlcpcb | ExportFormat::Kicad => return None,
    })
}

/// What the file or folder is called that shows something of this name.
pub fn export_name(stem: &str, format: ExportFormat) -> String {
    match file_type(format) {
        Some((_, extension)) => format!("{stem}.{extension}"),
        None if format == ExportFormat::Jlcpcb => format!("{stem} JLCPCB"),
        None => stem.to_owned(),
    }
}

/// Asks for a folder for several files or folders, which may hold others.
pub fn pick_folder_for_all<R: Runtime>(
    app: &AppHandle<R>,
    format: ExportFormat,
) -> Result<Option<PathBuf>, SessionError> {
    let title = match format {
        ExportFormat::Stl => "Export STL files: choose a folder",
        ExportFormat::Fabrication => "Export factory files: choose a folder",
        ExportFormat::Jlcpcb => "Export for JLCPCB: choose a folder",
        _ => "Export: choose a folder",
    };
    over_main_window(app).set_title(title).blocking_pick_folder().map(local_path).transpose()
}

/// What the user wants done about files or folders that are there already.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Existing {
    Replace,
    /// The new ones go into another folder.
    PickAgain,
    Keep,
}

/// The question that Windows asks itself about a single file. Enter presses the first button, so that one loses nothing.
pub fn ask_to_replace<R: Runtime>(app: &AppHandle<R>, names: &[&str], format: ExportFormat) -> Existing {
    const PICK_AGAIN: &str = "Another folder…";
    const REPLACE: &str = "Replace";
    const NAMED: usize = 10;
    let mut list = names.iter().take(NAMED).copied().collect::<Vec<_>>().join("\n");
    if names.len() > NAMED {
        list += &format!("\nand {} more", names.len() - NAMED);
    }
    let kind = if file_type(format).is_some() { "file" } else { "folder" };
    let (are_there, question) = match names {
        [_] => (format!("This {kind} is"), "Replace it?"),
        _ => (format!("These {kind}s are"), "Replace them?"),
    };
    let text = format!("{are_there} there already:\n\n{list}\n\n{question}");
    let buttons =
        MessageDialogButtons::YesNoCancelCustom(PICK_AGAIN.to_owned(), REPLACE.to_owned(), "Cancel".to_owned());
    let title = format!("Replace {kind}s");
    match message_over_main_window(app, text, &title).buttons(buttons).blocking_show_with_result() {
        MessageDialogResult::Custom(label) if label == REPLACE => Existing::Replace,
        MessageDialogResult::Custom(label) if label == PICK_AGAIN => Existing::PickAgain,
        _ => Existing::Keep,
    }
}

/// For a web view that does not respond. `refusal` is why the previous answer was not carried out.
pub fn ask_about_unsaved_work<R: Runtime>(app: &AppHandle<R>, refusal: Option<&str>) -> Answer {
    const SAVE: &str = "Save";
    const DISCARD: &str = "Discard";
    const QUESTION: &str = "The project has changes that are not saved, and the window does not respond. Save them \
                            before closing? Without saving, everything since the last save is lost.";
    let text = refusal.map_or_else(|| QUESTION.to_owned(), |reason| format!("Not closed: {reason}.\n\n{QUESTION}"));
    let buttons = MessageDialogButtons::YesNoCancelCustom(SAVE.to_owned(), DISCARD.to_owned(), "Cancel".to_owned());
    match message_over_main_window(app, text, "Unsaved changes").buttons(buttons).blocking_show_with_result() {
        MessageDialogResult::Custom(label) if label == SAVE => Answer::Save,
        MessageDialogResult::Custom(label) if label == DISCARD => Answer::Discard,
        _ => Answer::Cancel,
    }
}

fn message_over_main_window<R: Runtime>(app: &AppHandle<R>, text: String, title: &str) -> MessageDialogBuilder<R> {
    let dialog = app.dialog().message(text).title(title).kind(MessageDialogKind::Warning);
    match app.get_webview_window(MAIN) {
        Some(window) => dialog.parent(&window),
        None => dialog,
    }
}

fn over_main_window<R: Runtime>(app: &AppHandle<R>) -> FileDialogBuilder<R> {
    let dialog = app.dialog().file();
    match app.get_webview_window(MAIN) {
        Some(window) => dialog.set_parent(&window),
        None => dialog,
    }
}

fn local_path(picked: FilePath) -> Result<PathBuf, SessionError> {
    picked.into_path().map_err(|cause| {
        tracing::warn!(%cause, "the dialog returned something that is not a local path");
        SessionError::new(ErrorCode::InvalidArgs, "choose a file or folder on this computer")
    })
}

/// Turns a model name into a file name that Windows accepts.
pub fn file_stem(name: &str) -> String {
    let safe: String =
        name.chars().map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '_' } else { c }).collect();
    let safe = safe.trim().trim_end_matches(['.', ' ']);
    if safe.is_empty() {
        return FALLBACK_NAME.to_owned();
    }
    // Only the names of devices are left to be refused.
    if check_file_name(safe).is_ok() { safe.to_owned() } else { format!("_{safe}") }
}
