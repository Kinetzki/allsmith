//! Several boards that are exported at once.

use std::{
    fs::{self, OpenOptions},
    os::windows::fs::OpenOptionsExt,
    path::Path,
    sync::Arc,
};

use allsmith_desktop_lib::{
    dialogs::Existing,
    exchange::{ExportedAll, export_all_as_user, export_names},
};
use allsmith_doc_model::{BoardId, Command, ExportItem, Project};
use allsmith_electronics_model::{Board, BoardEdit, BoardOutline, CircuitEdit, Point, Shape, testing::Sample};
use allsmith_session::{
    Actor, ChangeRequest, ErrorCode, ExportFormat, Session, SessionError, testing::samples::electronics,
};
use serde_json::json;
use tempfile::TempDir;

use crate::support::{Window, on_disk};

const FORMATS: [ExportFormat; 2] = [ExportFormat::Jlcpcb, ExportFormat::Fabrication];

#[test]
fn t_shell_53_each_board_has_a_name_of_its_own_whichever_others_are_exported() {
    let mut project = Project::new("Drone");
    let names = ["ESC", "Power/5 V", "esc", "ESC"];
    let boards = names.map(|name| Board::new(BoardId::new(), name, None));
    project.boards = boards.iter().cloned().map(Arc::new).collect();
    let named = |format| {
        let all = export_names(&project, format);
        boards.each_ref().map(|board| all[&ExportItem::Board(board.id)].clone())
    };
    assert_eq!(named(FORMATS[0]), ["ESC JLCPCB", "Power_5 V JLCPCB", "esc (2) JLCPCB", "ESC (3) JLCPCB"]);
    assert_eq!(named(FORMATS[1]), ["ESC.zip", "Power_5 V.zip", "esc (2).zip", "ESC (3).zip"]);
}

/// Two boards, Main and Power. The folder for the files holds something else already.
struct Shop {
    window: Window,
    folder: TempDir,
    boards: [ExportItem; 2],
    samples: [Sample; 2],
}

fn change(session: &Session, commands: Vec<Command>) {
    let request = ChangeRequest { actor: Actor::User, base_revision: None, commands, label: None };
    session.apply(request).unwrap();
}

impl Shop {
    /// Power has two resistors that nothing joins, which is an error.
    fn new() -> Self {
        Self::with_power(&["R1", "R2"])
    }

    fn with_power(resistors: &[&str]) -> Self {
        let window = Window::new(|disk| (on_disk(), vec![disk.to_owned()]), false);
        window.open(window.disk.path());
        let session = window.session();
        let add = |name: &str, sample: &Sample| {
            let board = Board { name: name.to_owned(), ..sample.board() };
            let id = board.id;
            change(&session, electronics(sample, board));
            ExportItem::Board(id)
        };
        let samples = [Sample::new(), Sample::new().with("R", resistors)];
        let boards = [add("Main", &samples[0]), add("Power", &samples[1])];
        let folder = TempDir::new().unwrap();
        fs::write(folder.path().join("notes.txt"), "by hand").unwrap();
        Self { window, folder, boards, samples }
    }

    /// Both into the folder, although one has errors.
    fn export(
        &self,
        format: ExportFormat,
        answer: Existing,
    ) -> (Result<Option<ExportedAll>, SessionError>, Vec<String>) {
        self.export_some(&self.boards, format, answer)
    }

    fn export_some(
        &self,
        boards: &[ExportItem],
        format: ExportFormat,
        answer: Existing,
    ) -> (Result<Option<ExportedAll>, SessionError>, Vec<String>) {
        let mut asked = Vec::new();
        let pick = || Ok(Some(self.folder.path().to_owned()));
        let ask = |names: &[&str]| {
            asked.extend(names.iter().map(|name| (*name).to_owned()));
            answer
        };
        let result = export_all_as_user(&self.window.session(), boards, format, true, pick, ask);
        (result, asked)
    }

    fn change_board(&self, at: usize, command: impl FnOnce(BoardId) -> Command) {
        let ExportItem::Board(board) = self.boards[at] else { panic!("it is a board") };
        change(&self.window.session(), vec![command(board)]);
    }

    fn found(&self) -> Vec<String> {
        files_below(self.folder.path())
    }
}

/// With forward slashes, in order.
fn files_below(folder: &Path) -> Vec<String> {
    let mut files = Vec::new();
    for entry in fs::read_dir(folder).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().into_string().unwrap();
        if entry.file_type().unwrap().is_dir() {
            files.extend(files_below(&entry.path()).into_iter().map(|file| format!("{name}/{file}")));
        } else {
            files.push(name);
        }
    }
    files.sort();
    files
}

/// What stands in the folder after an export.
fn expected(format: ExportFormat) -> Vec<String> {
    let of_board = |name: &str| match format {
        ExportFormat::Jlcpcb => ["allsmith-export.json", "bom.csv", "cpl.csv", "gerbers.zip"]
            .map(|file| format!("{name} JLCPCB/{file}"))
            .to_vec(),
        _ => vec![format!("{name}.zip")],
    };
    let mut files = [of_board("Main"), of_board("Power"), vec!["notes.txt".to_owned()]].concat();
    files.sort();
    files
}

#[test]
fn t_shell_53_a_board_that_is_exported_alone_keeps_its_number() {
    let shop = Shop::new();
    shop.change_board(1, |board| Command::RenameBoard { board, name: "Main".to_owned() });
    shop.export_some(&shop.boards[1..], ExportFormat::Fabrication, Existing::Keep).0.unwrap();
    assert_eq!(shop.found(), ["Main (2).zip", "notes.txt"]);
}

#[test]
fn t_shell_54_each_board_gets_its_files_beside_what_is_there() {
    for (format, names) in FORMATS.into_iter().zip([["Main JLCPCB", "Power JLCPCB"], ["Main.zip", "Power.zip"]]) {
        let shop = Shop::new();
        let of_main = || {
            let made = shop.folder.path().join(names[0]);
            fs::read(if made.is_dir() { made.join("gerbers.zip") } else { made }).unwrap()
        };
        let (exported, asked) = shop.export(format, Existing::Keep);
        let exported = exported.unwrap().unwrap();
        assert_eq!((&*exported.folder, asked), (shop.folder.path(), vec![]));
        let paths: Vec<_> = exported.exported.iter().map(|one| one.path.file_name().unwrap().to_owned()).collect();
        assert_eq!(paths, names);
        assert!(exported.exported.iter().all(|one| one.copper.is_some()), "the window says what to order");
        assert_eq!(shop.found(), expected(format));

        let before = of_main();
        let shapes = vec![Shape::Rectangle { from: Point::ORIGIN, to: Point::um(60_000, 30_000) }];
        let edits = vec![BoardEdit::SetOutline { outline: BoardOutline::Own { shapes } }];
        shop.change_board(0, |board| Command::EditBoard { board, edits });
        let (kept, asked) = shop.export(format, Existing::Keep);
        assert_eq!((kept.unwrap().is_none(), asked), (true, names.map(str::to_owned).to_vec()), "asked about once");
        assert_eq!(of_main(), before);
        let (replaced, _) = shop.export(format, Existing::Replace);
        assert!(replaced.unwrap().is_some());
        assert_ne!(of_main(), before);
        assert_eq!(shop.found(), expected(format));
        assert_eq!(fs::read_to_string(shop.folder.path().join("notes.txt")).unwrap(), "by hand");
    }
}

#[test]
fn t_shell_54_a_folder_that_somebody_else_has_written_into_keeps_all_of_them_back() {
    let shop = Shop::new();
    shop.export(ExportFormat::Jlcpcb, Existing::Keep).0.unwrap();
    let main = shop.folder.path().join("Main JLCPCB");
    fs::remove_dir_all(&main).unwrap();
    fs::write(shop.folder.path().join("Power JLCPCB").join("order 1234.pdf"), "from JLCPCB").unwrap();
    let before = shop.found();
    let (refused, asked) = shop.export(ExportFormat::Jlcpcb, Existing::Replace);
    let refused = refused.unwrap_err();
    assert_eq!((refused.code, asked), (ErrorCode::FileExists, vec!["Power JLCPCB".to_owned()]));
    assert_eq!(refused.details["foreign"][0], "order 1234.pdf");
    assert_eq!(shop.found(), before, "no new files of one board beside old ones of the other");
}

#[test]
fn t_shell_54_a_file_that_another_program_has_open_is_told_with_what_is_there_already() {
    const FILE_SHARE_READ: u32 = 1;
    let cases = [("Power JLCPCB/bom.csv", "Main JLCPCB"), ("Power.zip", "Main.zip")];
    for (format, (open, written)) in FORMATS.into_iter().zip(cases) {
        let shop = Shop::new();
        shop.export(format, Existing::Keep).0.unwrap();
        let open = shop.folder.path().join(open);
        let program = OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(&open).unwrap();
        let refused = shop.export(format, Existing::Replace).0.unwrap_err();
        assert_eq!((refused.code, &refused.details["written"]), (ErrorCode::SaveFailed, &json!([written])));
        assert!(refused.message.contains("Power"), "{refused}");
        assert_eq!(shop.found(), expected(format));
        drop(program);
        shop.export(format, Existing::Replace).0.unwrap();
    }
}

#[test]
fn t_shell_54_boards_with_errors_are_refused_before_a_folder_is_picked() {
    let shop = Shop::new();
    let session = shop.window.session();
    for format in FORMATS {
        let nobody = |_: &[&str]| panic!("a question");
        let refused = export_all_as_user(&session, &shop.boards, format, false, || panic!("a folder"), nobody);
        let refused = refused.unwrap_err();
        assert_eq!(refused.code, ErrorCode::BoardHasProblems);
        assert_eq!(refused.details["boards"].as_array().unwrap().len(), 1, "{refused:?}");
    }
}

#[test]
fn t_shell_54_an_error_that_turns_up_after_the_folder_was_picked_keeps_all_back() {
    for format in FORMATS {
        let shop = Shop::with_power(&[]);
        let session = shop.window.session();
        let power = &shop.samples[1];
        let pick = || {
            let edits = vec![CircuitEdit::AddComponent { component: power.component("R", "R1") }];
            change(&session, vec![Command::EditCircuit { circuit: power.circuit.id, edits }]);
            Ok(Some(shop.folder.path().to_owned()))
        };
        let ask = |_: &[&str]| panic!("a question");
        let refused = export_all_as_user(&session, &shop.boards, format, false, pick, ask);
        assert_eq!(refused.unwrap_err().code, ErrorCode::BoardHasProblems);
        assert_eq!(shop.found(), ["notes.txt"]);
    }
}
