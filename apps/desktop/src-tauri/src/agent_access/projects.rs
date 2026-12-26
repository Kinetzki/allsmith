//! What agents may do with the projects of the app, each within its limit (D62).

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Weak},
};

use allsmith_agent_tools::{KnownProject, KnownProjects, Opened, ProjectDesk, ToolError, Window};
use allsmith_project_store::{check_file_name, is_project, locate_inside};
use allsmith_session::{OpenedKicad, SessionError, kicad_project_name};
use serde_json::{Value, json};

use super::AppWindow;
use crate::{
    events::{Event, Events},
    state::Desktop,
};

pub struct AgentProjects {
    desktop: Weak<Desktop>,
    window: Arc<AppWindow>,
    events: Events,
}

impl AgentProjects {
    pub fn new(desktop: Weak<Desktop>, window: Arc<AppWindow>, events: Events) -> Self {
        Self { desktop, window, events }
    }

    /// The user may have locked agents out since the call arrived.
    fn desktop(&self) -> Result<Arc<Desktop>, ToolError> {
        let desktop = self.desktop.upgrade().filter(|desktop| desktop.settings.get().agent_access);
        desktop.ok_or_else(|| refusal("NOT_ALLOWED", "The user has locked agents out."))
    }

    /// Nothing may get lost, neither in the project nor in the window, where a sketch can be half drawn.
    fn ready(&self) -> Result<Arc<Desktop>, ToolError> {
        self.desktop()?.projects.refuse_to_lose_work(false)?;
        if let Some(with) = self.window.state()?.busy_with {
            let message =
                format!("The user is busy with {with}, so the project was left alone. Ask them to finish first.");
            return Err(ToolError { details: json!({ "busy_with": with }), ..refusal("USER_BUSY", message) });
        }
        // Once more, because waiting for the window has taken its time.
        self.desktop()
    }

    /// The window hears of it after a failure as well if that has closed the project.
    fn switch<T>(
        &self,
        desktop: &Desktop,
        change: impl FnOnce(&Desktop) -> Result<T, SessionError>,
    ) -> Result<T, ToolError> {
        // Nothing stronger, or closing the project would wait for this.
        let opened = || desktop.projects.current().map_or_else(Weak::new, |project| Arc::downgrade(&project));
        let before = opened();
        let changed = change(desktop);
        if !Weak::ptr_eq(&before, &opened()) {
            (self.events)(Event::ProjectSwitched);
        }
        Ok(changed?)
    }
}

impl ProjectDesk for AgentProjects {
    fn known(&self) -> Result<KnownProjects, ToolError> {
        Ok(known(&*self.desktop()?))
    }

    fn create(&self, name: &str, kicad: Option<&str>) -> Result<Opened, ToolError> {
        let desktop = self.desktop()?;
        let place = desktop.settings.get().agent_projects.ok_or_else(|| {
            let message = "The user has not chosen a folder for projects of agents yet. Ask them to do so in the \
                           settings of allsmith.";
            refusal("NOT_ALLOWED", message)
        })?;
        check_file_name(name).map_err(|reason| {
            refusal("INVALID_ARGS", format!("name: a folder cannot be called so, because {reason}"))
        })?;
        let kicad = kicad.map(|path| kicad_project(&place, path)).transpose()?;
        self.ready()?;
        self.switch(&desktop, |desktop| desktop.create_project(&place.join(name), false))?;
        let from_kicad = kicad.map(|path| take_over(&desktop, &path)).transpose()?;
        Ok(Opened { from_kicad, ..opened(&desktop)? })
    }

    fn open(&self, project: &str) -> Result<Opened, ToolError> {
        let desktop = self.desktop()?;
        let found = find(known(&desktop), project)?;
        if !found.is_open {
            self.ready()?;
            self.switch(&desktop, |desktop| desktop.open_project(&found.folder, false))?;
        }
        opened(&desktop)
    }

    fn reload(&self) -> Result<Opened, ToolError> {
        self.desktop()?.projects.opened()?;
        let desktop = self.ready()?;
        self.switch(&desktop, |desktop| desktop.reload_project(false))?;
        opened(&desktop)
    }

    fn close(&self) -> Result<(), ToolError> {
        self.desktop()?.projects.opened()?;
        let desktop = self.ready()?;
        self.switch(&desktop, |desktop| desktop.projects.close(false))
    }
}

fn known(desktop: &Desktop) -> KnownProjects {
    let settings = desktop.settings.get();
    let open = desktop.projects.current().map(|project| project.folder.clone());
    let mut folders: Vec<PathBuf> = settings.recent.iter().map(PathBuf::from).collect();
    folders.extend(open.clone().filter(|open| !holds(&folders, open)));
    if let Some(place) = &settings.agent_projects {
        match projects_in(place) {
            Ok(found) => {
                let new: Vec<_> = found.into_iter().filter(|folder| !holds(&folders, folder)).collect();
                folders.extend(new);
            }
            Err(cause) => tracing::warn!(%cause, "the folder for projects of agents could not be read"),
        }
    }
    let is_open = |folder: &Path| open.as_ref().is_some_and(|open| is_same_text(open, folder));
    let projects = folders.into_iter().map(|folder| {
        let name = folder.file_name().unwrap_or(folder.as_os_str()).to_string_lossy().into_owned();
        KnownProject { name, is_open: is_open(&folder), folder }
    });
    KnownProjects { projects: projects.collect(), new_projects_in: settings.agent_projects }
}

fn projects_in(place: &Path) -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(place)? {
        let entry = entry?;
        // A link is no folder in this sense, and can lead anywhere.
        if entry.file_type()?.is_dir() && is_project(&entry.path()) {
            found.push(entry.path());
        }
    }
    found.sort();
    Ok(found)
}

fn holds(folders: &[PathBuf], folder: &Path) -> bool {
    folders.iter().any(|known| is_same_text(known, folder))
}

/// Compares the text only. Just looking at a path that an agent has made up can send the user's credentials to
/// another computer.
fn is_same_text(a: &Path, b: &Path) -> bool {
    a.components()
        .map(|part| part.as_os_str().to_ascii_lowercase())
        .eq(b.components().map(|part| part.as_os_str().to_ascii_lowercase()))
}

fn find(known: KnownProjects, wanted: &str) -> Result<KnownProject, ToolError> {
    let (by_folder, others): (Vec<_>, Vec<_>) =
        known.projects.into_iter().partition(|project| is_same_text(&project.folder, Path::new(wanted)));
    let mut matching = by_folder;
    if matching.is_empty() {
        matching = others.into_iter().filter(|project| project.name.eq_ignore_ascii_case(wanted)).collect();
    }
    match matching.len() {
        0 => Err(refusal(
            "NOT_FOUND",
            "You can only open the projects of list_projects: those that were open in allsmith before, and those in the \
             folder for projects of agents. Ask the user to open this one.",
        )),
        1 => Ok(matching.remove(0)),
        _ => Err(refusal("INVALID_ARGS", "project: several have this name. Give the `folder` of the one you mean.")),
    }
}

/// Checked in full before a project is made for it.
fn kicad_project(place: &Path, path: &str) -> Result<PathBuf, ToolError> {
    let path = Path::new(path);
    kicad_project_name(path)?;
    let missing = || {
        let message = "kicad: there is no such file in the folder for new projects. The path starts at that folder and \
                       stays in it.";
        refusal("NOT_FOUND", message)
    };
    let located = locate_inside(place, path).map_err(|cause| {
        tracing::warn!(%cause, "a KiCad project for a new project was refused");
        missing()
    })?;
    if located.is_file() { Ok(located) } else { Err(missing()) }
}

fn take_over(desktop: &Desktop, path: &Path) -> Result<OpenedKicad, ToolError> {
    let session = desktop.projects.session()?;
    session.open_kicad_from_outside(session.snapshot().revision, path).map_err(|refused| {
        let refused = ToolError::from(refused);
        ToolError { message: format!("{}. The new project is open, and empty", refused.message), ..refused }
    })
}

fn opened(desktop: &Desktop) -> Result<Opened, ToolError> {
    let project = desktop.projects.opened()?;
    let snapshot = project.session.snapshot();
    Ok(Opened {
        folder: project.folder.clone(),
        revision: snapshot.revision,
        recovery: project.session.recovery(),
        unsaved_changes: snapshot.dirty,
        from_kicad: None,
    })
}

fn refusal(code: &str, message: impl Into<String>) -> ToolError {
    ToolError { code: code.to_owned(), message: message.into(), details: Value::Null }
}
