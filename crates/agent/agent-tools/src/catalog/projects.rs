//! Which projects there are, and which of them is open.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    Opened, ProjectDesk,
    changes::to_json,
    pages,
    tool::{Outcome, Tool},
};

const LIST_PROJECTS: &str = "\
Lists the projects that you can open: those that were open in allsmith before, and those in the folder that the user has \
chosen for projects of agents. `new_projects_in` is that folder. While it is null you can create none; ask the user to \
choose one in the settings.

This tool and the others that change which project is open work only over the port of the app. Every program that comes \
in there works on the project that is open, so the user and other agents see each of these changes.";

const CREATE_PROJECT: &str = "\
Creates an empty project and opens it in allsmith, in place of the one that is open. `name` is the name of its folder, \
which must not exist yet. It lies in `new_projects_in` of list_projects.

`kicad` begins with a project of KiCad 8, 9 or 10 instead: the path of its .kicad_pro, .kicad_sch or .kicad_pcb file, \
starting at the same folder and staying in it. The files of KiCad are only read. The reply has the new `circuit` and \
`board`, and lists as `left_out` and `differences` what import_kicad would.

Nothing happens while the open project has unsaved changes or the router works on it (UNSAVED_WORK), or while the user \
is in the middle of something (USER_BUSY). The new project is on disk only once save_project was called.";

const OPEN_PROJECT: &str = "\
Opens a project of list_projects in allsmith, in place of the one that is open. `project` is its `name`, or its `folder` \
when two have the same name. Go on with get_model, because all ids and revisions are different there. When `recovery` is \
`available`, an earlier run has left unsaved work behind: call restore_project, or let the user decide.

Nothing happens while the open project has unsaved changes or the router works on it (UNSAVED_WORK), or while the user \
is in the middle of something (USER_BUSY). What was done before in the closed project can no longer be undone.";

const RELOAD_PROJECT: &str = "\
Reads the open project from its folder again, after another program has changed its files. Nothing happens while it has \
unsaved changes (UNSAVED_WORK) or the user is in the middle of something (USER_BUSY). What was done before can no longer \
be undone.";

const CLOSE_PROJECT: &str = "\
Closes the open project. allsmith stays open, and open_project or create_project go on from there. Do this only when the \
user asks for it. Nothing happens while it has unsaved changes or the router works on it (UNSAVED_WORK), or while the \
user is in the middle of something (USER_BUSY).";

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Nothing {}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct CreateProject {
    name: String,
    kicad: Option<String>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct OpenProject {
    project: String,
}

pub fn tools() -> Vec<Tool> {
    vec![
        Tool::projects("list_projects", LIST_PROJECTS, list_projects).read_only(),
        Tool::projects("create_project", CREATE_PROJECT, create_project),
        Tool::projects("open_project", OPEN_PROJECT, open_project),
        Tool::projects("reload_project", RELOAD_PROJECT, reload_project),
        Tool::projects("close_project", CLOSE_PROJECT, close_project),
    ]
}

fn list_projects(desk: &dyn ProjectDesk, _: Nothing) -> Outcome {
    let known = desk.known()?;
    Ok(json!({
        "projects": pages::first_of(&known.projects)?,
        "new_projects_in": known.new_projects_in,
    }))
}

fn create_project(desk: &dyn ProjectDesk, CreateProject { name, kicad }: CreateProject) -> Outcome {
    describe(&desk.create(&name, kicad.as_deref())?)
}

fn open_project(desk: &dyn ProjectDesk, OpenProject { project }: OpenProject) -> Outcome {
    describe(&desk.open(&project)?)
}

fn reload_project(desk: &dyn ProjectDesk, _: Nothing) -> Outcome {
    describe(&desk.reload()?)
}

fn close_project(desk: &dyn ProjectDesk, _: Nothing) -> Outcome {
    desk.close()?;
    Ok(json!({ "closed": true }))
}

fn describe(opened: &Opened) -> Outcome {
    let mut shown = json!({
        "folder": opened.folder,
        "revision": opened.revision,
        "recovery": opened.recovery,
        "unsaved_changes": opened.unsaved_changes,
    });
    if let Some(kicad) = &opened.from_kicad {
        shown["circuit"] = to_json(&kicad.circuit)?;
        shown["board"] = to_json(&kicad.board)?;
        shown["left_out"] = pages::first_of(&kicad.left_out)?;
        shown["differences"] = pages::first_of(&kicad.differences)?;
    }
    Ok(shown)
}
