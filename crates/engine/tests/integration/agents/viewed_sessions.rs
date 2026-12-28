use std::fs;
use std::path::{Path, PathBuf};

use omegaterm_engine::agents::programs::RunningProgram;
use omegaterm_engine::agents::resumable::ConversationPlaces;
use omegaterm_engine::contract::agents::AgentId;
use omegaterm_engine::contract::events::AgentWorktree;
use omegaterm_engine::contract::layout::PaneAgent;
use omegaterm_engine::contract::shells::ShellId;
use tempfile::TempDir;

use super::sample_checkout::SampleCheckout;
use super::stage::{LOOK_TIME, Stage, built_in_catalogue, program};

const VIEWER: u32 = 200;
const STARTED: u64 = 1_700_000_000;
const TITLE_OF_LIST: &str = "claude agents";
const LIST_ARGUMENTS: [&str; 2] = ["claude", "agents"];
const UNWATCHED: &str = r#","unwatched":true"#;
const FIRST: Session<'static> = Session {
    program: 300,
    job: "job-1",
    conversation: "talk-1",
    name: "Palette",
};
const SECOND: Session<'static> = Session {
    program: 301,
    job: "job-2",
    conversation: "talk-2",
    name: "Brainstorm",
};

#[derive(Clone, Copy)]
struct Session<'record> {
    program: u32,
    job: &'record str,
    conversation: &'record str,
    name: &'record str,
}

struct RecordedPlace<'record> {
    login: &'record Path,
    folder: &'record Path,
    further_fields: &'record str,
}

struct Viewing {
    stage: Stage,
    checkout: SampleCheckout,
    first_folder: PathBuf,
    second_folder: PathBuf,
    home: TempDir,
}

fn write(file: &Path, text: &str) {
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

fn viewer(command_line: &[&str]) -> RunningProgram {
    RunningProgram {
        id: VIEWER,
        started: STARTED,
        ..program(command_line)
    }
}

fn view_of(session: Session<'_>) -> PaneAgent {
    PaneAgent {
        agent: AgentId("claude".into()),
        launcher: "claude".into(),
        conversation: Some(session.conversation.into()),
        login_folder: None,
        background_session: Some(session.job.into()),
    }
}

impl Session<'_> {
    fn record_file(&self, login: &Path) -> PathBuf {
        login.join(format!("sessions/{}.json", self.program))
    }

    fn write_record(&self, place: &RecordedPlace<'_>) {
        let Self {
            program,
            job,
            conversation,
            name,
        } = self;
        let folder = serde_json::to_string(place.folder).unwrap();
        let further_fields = place.further_fields;
        let text = format!(
            r#"{{"pid":{program},"sessionId":"{conversation}","startedAt":{STARTED}500,"kind":"bg",
            "jobId":"{job}","name":"{name}","cwd":{folder}{further_fields}}}"#
        );
        write(&self.record_file(place.login), &text);
    }
}

impl Viewing {
    fn prepared() -> Self {
        let home = TempDir::new().unwrap();
        let checkout = SampleCheckout::named("shop", home.path());
        let first_folder = checkout.worktree("palette-tree");
        let second_folder = checkout.worktree("brainstorm-tree");
        let mut stage = Stage::new();
        stage.facts.shell = Some(ShellId::Zsh);
        stage.set_variables(&[]);
        stage.tracker.remember_conversations(ConversationPlaces {
            home: home.path().into(),
            reports: home.path().join("reports"),
        });
        for session in [FIRST, SECOND] {
            stage.start_in_background(session.program, STARTED);
        }
        let viewing = Self {
            stage,
            checkout,
            first_folder,
            second_folder,
            home,
        };
        viewing.record(FIRST, &viewing.first_folder);
        viewing.record(SECOND, &viewing.second_folder);
        viewing
    }

    fn of_first() -> Self {
        let mut viewing = Self::prepared();
        viewing.use_shell_folder(&viewing.first_folder.clone());
        viewing.attach_first();
        viewing
    }

    fn use_shell_folder(&mut self, folder: &Path) {
        let pane = self.stage.facts.pane;
        self.stage.local_folders.insert(pane, folder.into());
    }

    fn attach_first(&mut self) {
        let command = built_in_catalogue().command_to_start(&view_of(FIRST), &ShellId::Zsh);
        self.stage.facts.command.text = command;
        self.run(&["claude", "attach", FIRST.job]);
    }

    fn start(&mut self, command_line: &[&str]) {
        self.stage.facts.command.text = Some(command_line.join(" "));
        self.run(command_line);
    }

    fn run(&mut self, command_line: &[&str]) {
        self.stage.start_programs(vec![viewer(command_line)]);
        self.stage.wait(LOOK_TIME * 2);
    }

    fn login(&self) -> PathBuf {
        self.home.path().join(".claude")
    }

    fn record(&self, session: Session<'_>, folder: &Path) {
        session.write_record(&RecordedPlace {
            login: &self.login(),
            folder,
            further_fields: "",
        });
    }

    fn record_as_unwatched(&self, session: Session<'_>, folder: &Path) {
        session.write_record(&RecordedPlace {
            login: &self.login(),
            folder,
            further_fields: UNWATCHED,
        });
    }

    fn end(&mut self, session: Session<'_>) {
        fs::remove_file(session.record_file(&self.login())).unwrap();
        self.stage.end_in_background(session.program);
        self.stage.wait(LOOK_TIME * 2);
    }

    fn show(&mut self, title: &str) {
        self.stage.facts.screen.title = title.into();
        self.stage.wait(LOOK_TIME * 2);
    }

    fn leave_first(&mut self) {
        self.stage.replace_programs(vec![viewer(&LIST_ARGUMENTS)]);
        self.show(TITLE_OF_LIST);
    }

    fn open_second(&mut self) {
        self.leave_first();
        self.show(SECOND.name);
    }

    fn place(&self) -> Option<&AgentWorktree> {
        self.stage
            .worktrees
            .get(&self.stage.facts.pane)
            .map(|tracked| &tracked.place)
    }

    fn worktree(&self) -> Option<&str> {
        self.place()?.repository.as_ref()?.worktree.as_deref()
    }

    fn remembered(&self) -> Option<&PaneAgent> {
        self.stage.resumable.last()?.as_ref()
    }

    fn assert_second_is_shown(&self) {
        assert_eq!(self.worktree(), Some("brainstorm-tree"));
        assert_eq!(self.remembered(), Some(&view_of(SECOND)));
    }

    fn assert_no_place_is_claimed(&self) {
        let place = self.place().expect("the place of the shell must be hidden");
        assert_eq!(place.name, "Claude Code");
        assert_eq!(place.repository, None);
    }

    fn assert_no_session_is_claimed(&self) {
        self.assert_no_place_is_claimed();
        assert_eq!(self.remembered(), None);
    }
}

#[test]
fn a_view_of_its_first_session_stays_as_it_was() {
    let mut viewing = Viewing::of_first();
    for title in ["", FIRST.name, SECOND.name] {
        viewing.show(title);
        assert_eq!(viewing.place(), None);
    }
    assert_eq!(viewing.stage.resumable, [Some(view_of(FIRST))]);
}

#[test]
fn another_session_opened_in_the_view_is_shown_and_remembered() {
    let mut viewing = Viewing::of_first();

    viewing.open_second();
    viewing.assert_second_is_shown();

    for title in ["◐ Brainstorm", "◑ Brainstorm", "✳ Brainstorm"] {
        viewing.show(title);
        viewing.assert_second_is_shown();
    }
}

#[test]
fn a_session_in_the_main_checkout_shows_the_project_without_a_worktree() {
    let mut viewing = Viewing::of_first();
    viewing.record(SECOND, &viewing.checkout.main);

    viewing.open_second();

    let place = viewing.place().unwrap();
    assert_eq!(place.name, "shop");
    assert_eq!(place.repository.as_ref().unwrap().worktree, None);
    assert_eq!(viewing.remembered(), Some(&view_of(SECOND)));
}

#[test]
fn the_list_of_agents_claims_no_session() {
    let mut viewing = Viewing::of_first();

    viewing.leave_first();

    viewing.assert_no_session_is_claimed();
}

#[test]
fn an_unknown_title_after_leaving_claims_no_session() {
    let mut viewing = Viewing::of_first();
    viewing.leave_first();
    for title in ["", "Brain", "Brainstorm 2", "? Brainstorm"] {
        viewing.show(title);
        viewing.assert_no_session_is_claimed();
    }
}

#[test]
fn returning_to_the_first_session_shows_and_remembers_it_again() {
    let mut viewing = Viewing::of_first();
    viewing.open_second();
    viewing.leave_first();

    viewing.show(FIRST.name);

    assert_eq!(viewing.worktree(), Some("palette-tree"));
    assert_eq!(viewing.remembered(), Some(&view_of(FIRST)));
}

#[test]
fn another_session_is_found_after_a_first_session_without_a_record() {
    let mut viewing = Viewing::prepared();
    viewing.use_shell_folder(&viewing.first_folder.clone());
    viewing.end(FIRST);
    fs::remove_file(SECOND.record_file(&viewing.login())).unwrap();
    viewing.attach_first();
    viewing.leave_first();
    viewing.record(SECOND, &viewing.second_folder);

    viewing.show(SECOND.name);

    viewing.assert_second_is_shown();
}

#[test]
fn a_view_that_keeps_its_command_line_is_followed_by_its_title() {
    let mut viewing = Viewing::of_first();

    viewing.show(TITLE_OF_LIST);
    viewing.assert_no_session_is_claimed();

    viewing.show(SECOND.name);
    viewing.assert_second_is_shown();
}

#[test]
fn two_running_sessions_with_one_name_are_never_chosen_between() {
    let mut viewing = Viewing::of_first();
    let namesake = Session {
        name: SECOND.name,
        ..FIRST
    };
    viewing.record_as_unwatched(namesake, &viewing.first_folder);

    viewing.open_second();
    viewing.assert_no_session_is_claimed();

    viewing.record(FIRST, &viewing.first_folder);
    viewing.stage.wait(LOOK_TIME * 2);
    viewing.assert_second_is_shown();
}

#[test]
fn a_stopped_session_with_the_same_name_makes_the_title_unclear() {
    let mut viewing = Viewing::of_first();
    let state = viewing.login().join("jobs/job-9/state.json");
    write(&state, r#"{"state":"stopped","name":"Brainstorm"}"#);

    viewing.open_second();
    viewing.assert_no_session_is_claimed();

    fs::remove_dir_all(state.parent().unwrap()).unwrap();
    viewing.stage.wait(LOOK_TIME * 2);
    viewing.assert_second_is_shown();
}

#[test]
fn a_name_that_looks_like_a_marked_name_is_unclear() {
    let mut viewing = Viewing::of_first();
    let marked = Session {
        name: "✳ Brainstorm",
        ..FIRST
    };
    viewing.record(marked, &viewing.first_folder);

    viewing.leave_first();
    viewing.show("✳ Brainstorm");

    viewing.assert_no_session_is_claimed();
}

#[test]
fn a_session_that_nobody_watches_is_not_the_one_in_the_view() {
    let mut viewing = Viewing::of_first();
    viewing.record_as_unwatched(SECOND, &viewing.second_folder);

    viewing.open_second();

    viewing.assert_no_session_is_claimed();
}

#[test]
fn a_session_of_another_login_is_not_taken_for_the_one_in_the_view() {
    let mut viewing = Viewing::prepared();
    let other_login = viewing.home.path().join("accounts/other");
    fs::remove_file(SECOND.record_file(&viewing.login())).unwrap();
    SECOND.write_record(&RecordedPlace {
        login: &other_login,
        folder: &viewing.second_folder,
        further_fields: "",
    });
    let login_text = other_login.to_string_lossy();
    viewing
        .stage
        .set_variables(&[("CLAUDE_CONFIG_DIR", &login_text)]);
    viewing.start(&["claude"]);
    viewing.stage.end_command(0);
    viewing.stage.set_variables(&[]);
    viewing.use_shell_folder(&viewing.first_folder.clone());
    viewing.attach_first();

    viewing.open_second();

    viewing.assert_no_session_is_claimed();
}

#[test]
fn the_end_of_the_shown_session_claims_no_session() {
    let mut viewing = Viewing::of_first();
    viewing.open_second();

    viewing.end(SECOND);

    viewing.assert_no_session_is_claimed();
}

#[test]
fn a_shown_session_whose_folder_was_removed_claims_no_worktree() {
    let mut viewing = Viewing::of_first();
    viewing.open_second();

    fs::remove_dir_all(&viewing.second_folder).unwrap();
    viewing.stage.wait(LOOK_TIME);

    viewing.assert_no_place_is_claimed();
    assert_eq!(viewing.remembered(), Some(&view_of(SECOND)));
}

#[test]
fn a_removed_folder_of_the_shell_is_not_shown_as_a_worktree() {
    let mut viewing = Viewing::of_first();

    fs::remove_dir_all(&viewing.first_folder).unwrap();
    viewing.stage.wait(LOOK_TIME);
    viewing.assert_no_place_is_claimed();
    assert_eq!(viewing.remembered(), Some(&view_of(FIRST)));

    viewing.record(FIRST, &viewing.checkout.main);
    viewing.stage.wait(LOOK_TIME * 2);
    assert_eq!(viewing.place().unwrap().name, "shop");

    viewing.open_second();
    viewing.assert_second_is_shown();
}

#[test]
fn a_session_attached_again_after_a_restart_shows_its_own_worktree() {
    let mut viewing = Viewing::prepared();
    viewing.use_shell_folder(&viewing.second_folder.clone());

    viewing.attach_first();

    assert_eq!(viewing.worktree(), Some("palette-tree"));
    assert_eq!(viewing.stage.resumable, [Some(view_of(FIRST))]);
}

#[test]
fn a_session_that_the_person_attached_elsewhere_leaves_the_place_of_the_shell() {
    let mut viewing = Viewing::prepared();
    viewing.use_shell_folder(&viewing.second_folder.clone());

    viewing.start(&["claude", "attach", FIRST.job]);

    assert_eq!(viewing.place(), None);
    assert_eq!(viewing.stage.resumable, [Some(view_of(FIRST))]);
}

#[test]
fn the_end_of_the_view_gives_the_place_back_to_the_shell() {
    let mut viewing = Viewing::of_first();
    viewing.open_second();

    viewing.stage.end_command(0);

    assert_eq!(viewing.place(), None);
    assert_eq!(viewing.remembered(), None);
}

#[test]
fn an_ordinary_agent_is_not_followed_by_its_title() {
    for command_line in [&["claude"][..], &LIST_ARGUMENTS] {
        let mut viewing = Viewing::prepared();
        viewing.use_shell_folder(&viewing.first_folder.clone());
        viewing.start(command_line);
        let remembered = viewing.stage.resumable.clone();

        for title in [TITLE_OF_LIST, SECOND.name] {
            viewing.show(title);
        }

        assert_eq!(viewing.place(), None);
        assert_eq!(viewing.stage.resumable, remembered);
    }
}

#[test]
fn the_name_of_a_session_is_never_remembered() {
    let mut viewing = Viewing::of_first();
    viewing.open_second();

    let remembered = format!("{:?}", viewing.stage.resumable);

    assert!(!remembered.contains(SECOND.name));
}
