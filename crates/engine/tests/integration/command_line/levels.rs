use std::fs;
use std::path::PathBuf;

use crossbeam_channel::unbounded;
use omegaterm_engine::command_line::completions::{FoundCompletions, TypedText};
use omegaterm_engine::command_line::fish_files::FishFiles;
use omegaterm_engine::command_line::prompt::PromptUser;
use omegaterm_engine::command_line::session::levels::{
    Answer, LevelAnswer, LevelIdentity, LevelNumber, LevelSetup, ShellLevel, ShellLevels,
    ShellLocation,
};
use omegaterm_engine::command_line::session::{AnsweredCompletions, CompletionState};
use omegaterm_engine::contract::input::{Key, KeyAction, KeyPress, Modifiers, NamedKey};
use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::contract::snapshot::Completion;
use omegaterm_engine::folders::BundledFolders;
use omegaterm_engine::shells::adapter::adapter_for;
use omegaterm_engine::shells::remote::adapter::adapter_elsewhere;
use omegaterm_engine::shells::remote::start::LoginShell;
use tempfile::TempDir;

use crate::shells::adapters::setup_for;

const FIRST_QUESTION: u64 = 1;

fn level(number: LevelNumber) -> ShellLevel {
    let bundled = BundledFolders::of_current_program().unwrap();
    let (inputs, _) = unbounded();
    ShellLevel::new(LevelSetup {
        identity: LevelIdentity {
            number,
            location: ShellLocation::ThisComputer,
            user: PromptUser::at_home("me".into()),
            is_switched_user: false,
            secret: format!("secret of {number}"),
            messages: PathBuf::from("/messages"),
        },
        folder: "/start".into(),
        adapter: adapter_for(setup_for(ShellId::Cmd, &bundled.shell_scripts())),
        completing: CompletionState::new(&bundled),
        inputs,
    })
}

struct TwoLevels {
    levels: ShellLevels,
    second: LevelNumber,
}

fn two_levels() -> TwoLevels {
    let mut levels = ShellLevels::new(level(LevelNumber::FIRST));
    let second = levels.next_number();
    levels.add(level(second));
    TwoLevels { levels, second }
}

fn ask_for_completions(level: &mut ShellLevel) {
    level.completing.note_key(&KeyPress {
        key: Key::Named(NamedKey::Tab),
        modifiers: Modifiers::default(),
        produced_text: None,
        action: KeyAction::Press,
    });
    level.look_for_completions(TypedText {
        text: "ap".into(),
        cursor: 2,
    });
}

fn answer_for(level: LevelNumber, choices: [&str; 2]) -> LevelAnswer {
    let items = choices.map(|text| Completion {
        text: text.into(),
        description: None,
    });
    LevelAnswer {
        level,
        answer: Answer::Completions(AnsweredCompletions {
            number: FIRST_QUESTION,
            found: Some(FoundCompletions {
                start: 0,
                length: 2,
                items: items.into(),
            }),
        }),
    }
}

fn offered_in(level: &ShellLevel) -> Vec<String> {
    let Some(menu) = level.completing.menu() else {
        return Vec::new();
    };
    let entries = menu.list().entries;
    entries.into_iter().map(|entry| entry.text).collect()
}

#[test]
fn a_late_answer_only_reaches_the_level_that_asked() {
    let TwoLevels { mut levels, second } = two_levels();
    levels.all_mut().for_each(ask_for_completions);

    levels.take_answer(answer_for(LevelNumber::FIRST, ["api", "app"]));
    assert_eq!(offered_in(levels.current()), Vec::<String>::new());
    levels.take_answer(answer_for(second, ["apt", "apropos"]));
    assert_eq!(offered_in(levels.current()), ["apt", "apropos"]);

    levels.go_back_to(LevelNumber::FIRST);
    assert_eq!(offered_in(levels.current()), ["api", "app"]);
}

#[test]
fn an_answer_for_a_level_that_has_ended_is_dropped() {
    let TwoLevels { mut levels, second } = two_levels();
    levels.all_mut().for_each(ask_for_completions);
    let ended = levels.go_back_to(LevelNumber::FIRST);
    assert_eq!(ended.len(), 1);
    let third = levels.next_number();
    assert_ne!(third, second);
    levels.add(level(third));
    ask_for_completions(levels.current_mut());

    levels.take_answer(answer_for(second, ["apt", "apropos"]));

    for level in levels.all() {
        assert_eq!(offered_in(level), Vec::<String>::new());
    }
}

#[test]
fn going_back_ends_every_level_above_and_never_the_first() {
    let TwoLevels { mut levels, second } = two_levels();
    let third = levels.next_number();
    levels.add(level(third));
    assert!(levels.is_current(third));

    let ended = levels.go_back_to(second);
    assert_eq!(ended.len(), 1);
    assert!(levels.is_current(second));
    assert!(levels.go_back_to(third).is_empty());
    assert!(levels.is_current(second));

    assert_eq!(levels.go_back_to(LevelNumber::FIRST).len(), 1);
    assert!(levels.go_back_to(LevelNumber::FIRST).is_empty());
    assert!(levels.is_current(LevelNumber::FIRST));
}

#[test]
fn a_secret_belongs_to_exactly_one_level() {
    let TwoLevels { mut levels, second } = two_levels();
    let secret_of_second = levels.current().identity.secret.clone();
    assert_eq!(levels.number_of_secret(&secret_of_second), Some(second));
    assert_eq!(levels.number_of_secret("another"), None);

    levels.go_back_to(LevelNumber::FIRST);
    assert_eq!(levels.number_of_secret(&secret_of_second), None);
}

fn levels_with(login_shells: &[LoginShell]) -> ShellLevels {
    let mut levels = ShellLevels::new(level(LevelNumber::FIRST));
    for login_shell in login_shells {
        let mut further = level(levels.next_number());
        further.use_adapter(adapter_elsewhere(*login_shell, "/home/me".into()));
        levels.add(further);
    }
    levels
}

#[test]
fn encoded_commands_stay_in_a_level_only_if_no_level_below_reads_them() {
    for login_shell in [LoginShell::Bash, LoginShell::Zsh] {
        assert!(levels_with(&[login_shell]).only_current_reads_encoded_commands());
        let above_sh = levels_with(&[LoginShell::Sh, login_shell]);
        assert!(above_sh.only_current_reads_encoded_commands());
        for below in [LoginShell::Bash, LoginShell::Zsh] {
            let directly_above = levels_with(&[below, login_shell]);
            assert!(!directly_above.only_current_reads_encoded_commands());
            let further_above = levels_with(&[below, LoginShell::Sh, login_shell]);
            assert!(!further_above.only_current_reads_encoded_commands());
        }
    }
    for login_shell in [LoginShell::Sh, LoginShell::OldBash] {
        assert!(!levels_with(&[login_shell]).only_current_reads_encoded_commands());
        let above_bash = levels_with(&[LoginShell::Bash, login_shell]);
        assert!(!above_bash.only_current_reads_encoded_commands());
    }
}

#[test]
fn each_level_keeps_its_files_in_a_folder_of_its_own() {
    let pane = TempDir::new().unwrap();
    let TwoLevels { second, .. } = two_levels();
    let first_folder = FishFiles::folder_of_level(pane.path(), LevelNumber::FIRST);
    let second_folder = FishFiles::folder_of_level(pane.path(), second);
    assert_eq!(first_folder, pane.path());
    assert!(second_folder.starts_with(pane.path()));

    let first = FishFiles::in_folder(&first_folder).unwrap();
    let other = FishFiles::in_folder(&second_folder).unwrap();
    first.write_names_script("first").unwrap();
    other.write_names_script("second").unwrap();

    let names_in = |folder: &PathBuf| fs::read_to_string(folder.join("names.fish")).unwrap();
    assert_eq!(names_in(&first_folder), "first");
    assert_eq!(names_in(&second_folder), "second");
}

#[test]
fn a_place_and_a_user_are_separate_questions() {
    let own = level(LevelNumber::FIRST);
    let mut of_other_user = level(LevelNumber::FIRST);
    of_other_user.identity.is_switched_user = true;
    let mut in_linux = level(LevelNumber::FIRST);
    in_linux.identity.location = ShellLocation::Distribution("Ubuntu".into());

    assert!(!own.is_asked_through_the_terminal() && !own.has_files_elsewhere());
    assert!(of_other_user.is_asked_through_the_terminal());
    assert!(!of_other_user.has_files_elsewhere());
    assert!(in_linux.is_asked_through_the_terminal() && in_linux.has_files_elsewhere());
}

#[test]
fn another_user_shares_the_history_of_the_place() {
    let history = |location: ShellLocation, is_switched_user: bool| {
        let mut level = level(LevelNumber::FIRST);
        level.identity.location = location;
        level.identity.is_switched_user = is_switched_user;
        level.history_elsewhere()
    };
    let in_linux = ShellLocation::Distribution("Ubuntu".into());
    assert_eq!(history(ShellLocation::ThisComputer, false), None);
    let of_root_here = history(ShellLocation::ThisComputer, true);
    assert_eq!(of_root_here.as_deref(), Some("fish"));
    assert_eq!(history(in_linux.clone(), true), history(in_linux, false));
}
