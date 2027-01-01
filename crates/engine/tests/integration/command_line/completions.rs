use std::fs;
use std::path::{MAIN_SEPARATOR, Path};

use omegaterm_engine::command_line::completions::files::{
    FilePlaces, batch_files_in, complete, exe_files_in,
};
use omegaterm_engine::command_line::completions::git::GitCompletions;
use omegaterm_engine::command_line::completions::menu::{CompletionMenu, MenuMove, OpenedMenu};
use omegaterm_engine::command_line::completions::{FoundCompletions, TypedText, plain_completion};
use omegaterm_engine::folders::BundledFolders;
use tempfile::TempDir;

fn texts(found: &FoundCompletions) -> Vec<&str> {
    found.items.iter().map(|item| item.text.as_str()).collect()
}

fn typed(text: &str) -> TypedText {
    TypedText {
        text: text.into(),
        cursor: text.chars().count(),
    }
}

fn found(start: usize, length: usize, items: &[&str]) -> FoundCompletions {
    FoundCompletions {
        start,
        length,
        items: items.iter().map(|item| plain_completion(*item)).collect(),
    }
}

fn opened(text: &str, choices: FoundCompletions) -> CompletionMenu {
    match CompletionMenu::open(typed(text), choices) {
        OpenedMenu::Menu(menu) => menu,
        other => panic!("{other:?}"),
    }
}

mod git {
    use super::*;

    fn complete_git(text: &str) -> Option<FoundCompletions> {
        let bundled = BundledFolders::of_current_program().unwrap();
        let list = fs::read_to_string(bundled.assets().join("git-commands.txt")).unwrap();
        let repository = TempDir::new().unwrap();
        GitCompletions::from_list(&list).complete(text, repository.path())
    }

    #[test]
    fn commands_come_with_descriptions() {
        let found = complete_git("dir | git ch").unwrap();
        assert_eq!(texts(&found), ["checkout", "cherry", "cherry-pick"]);
        assert_eq!(
            found.items[0].description.as_deref(),
            Some("Switch branch or restore files")
        );
        assert_eq!((found.start, found.length), (10, 2));
    }

    #[test]
    fn commands_are_found_in_any_letter_case() {
        let found = complete_git("git CHECK").unwrap();
        assert_eq!(texts(&found), ["checkout"]);
    }

    #[test]
    fn options_belong_to_their_command() {
        let found = complete_git("git commit --am").unwrap();
        assert_eq!(texts(&found), ["--amend"]);
        assert_eq!(complete_git("git commit file"), None);
    }

    #[test]
    fn other_programs_are_left_alone() {
        assert_eq!(complete_git("github ch"), None);
        assert_eq!(complete_git("git"), None);
        assert_eq!(complete_git("echo git"), None);
    }

    #[test]
    fn every_command_has_a_description() {
        let found = complete_git("git ").unwrap();
        assert!(found.items.len() > 40);
        assert!(found.items.iter().all(|item| item.description.is_some()));
    }

    #[test]
    fn branches_come_from_the_repository() {
        let repository = TempDir::new().unwrap();
        let git = |arguments: &[&str]| {
            let finished = std::process::Command::new("git")
                .arg("-C")
                .arg(repository.path())
                .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
                .args([
                    "-c",
                    "commit.gpgsign=false",
                    "-c",
                    "core.hooksPath=/dev/null",
                ])
                .args(arguments)
                .output()
                .unwrap();
            assert!(finished.status.success());
        };
        git(&["init", "--quiet", "--initial-branch=main"]);
        git(&["commit", "--quiet", "--allow-empty", "--message=start"]);
        git(&["branch", "feature/tabs"]);
        let list = "switch | Switch branch | --create";
        let found = GitCompletions::from_list(list)
            .complete("git switch fea", repository.path())
            .unwrap();
        assert_eq!(texts(&found), ["feature/tabs"]);
    }
}

mod files_and_programs {
    use super::*;

    fn places(folder: &Path) -> FilePlaces {
        FilePlaces {
            folder: folder.into(),
            program_folders: vec![folder.join("programs")],
        }
    }

    fn example() -> TempDir {
        let files = TempDir::new().unwrap();
        fs::create_dir_all(files.path().join("programs")).unwrap();
        fs::create_dir_all(files.path().join("Start here")).unwrap();
        for file in [
            "programs/starter.exe",
            "programs/STAGE.BAT",
            "programs/start.txt",
        ] {
            fs::write(files.path().join(file), "").unwrap();
        }
        fs::write(files.path().join("Start here/notes.txt"), "").unwrap();
        files
    }

    #[test]
    fn the_first_word_offers_programs_commands_and_files() {
        let files = example();
        let found = complete("sta", &places(files.path()));
        let folder = format!("\"Start here{MAIN_SEPARATOR}\"");
        assert_eq!(
            texts(&found),
            ["STAGE", folder.as_str(), "start", "starter"]
        );
        assert_eq!((found.start, found.length), (0, 3));
    }

    #[test]
    fn later_words_offer_only_files() {
        let files = example();
        let found = complete("dir pro", &places(files.path()));
        assert_eq!(texts(&found), [format!("programs{MAIN_SEPARATOR}")]);
    }

    #[test]
    fn a_word_after_a_separator_is_a_command_again() {
        let files = example();
        let found = complete("dir & sta", &places(files.path()));
        assert_eq!(texts(&found).len(), 4);
        assert_eq!(found.start, 6);
    }

    #[test]
    fn a_quoted_path_continues_inside_its_folder() {
        let files = example();
        let found = complete("type \"start here/no", &places(files.path()));
        assert_eq!(found.start, 5);
        let is_case_kept = files.path().join("start here").exists();
        assert_eq!(found.items.len(), usize::from(is_case_kept));
        assert!(
            complete("type missing/", &places(files.path()))
                .items
                .is_empty()
        );
    }

    #[test]
    fn batch_files_are_known_by_their_name() {
        let files = example();
        assert_eq!(batch_files_in(&files.path().join("programs")), ["STAGE"]);
        assert!(batch_files_in(Path::new("/missing")).is_empty());
    }

    #[test]
    fn exe_files_are_known_by_their_name() {
        let files = example();
        assert_eq!(exe_files_in(&files.path().join("programs")), ["starter"]);
    }
}

mod menu {
    use super::*;

    #[test]
    fn one_choice_is_filled_in_at_once() {
        let only = CompletionMenu::open(typed("git comm"), found(4, 4, &["commit"]));
        assert_eq!(only, OpenedMenu::OnlyChoice(typed("git commit ")));
        let folder = CompletionMenu::open(typed("cd s"), found(3, 1, &["src/"]));
        assert_eq!(folder, OpenedMenu::OnlyChoice(typed("cd src/")));
        let nothing = CompletionMenu::open(typed("x"), found(0, 1, &[]));
        assert_eq!(nothing, OpenedMenu::Nothing);
    }

    #[test]
    fn text_after_the_cursor_stays() {
        let before_more = TypedText {
            text: "git comm --amend".into(),
            cursor: 8,
        };
        let only = CompletionMenu::open(before_more, found(4, 4, &["commit"]));
        let expected = TypedText {
            text: "git commit --amend".into(),
            cursor: 10,
        };
        assert_eq!(only, OpenedMenu::OnlyChoice(expected));
    }

    #[test]
    fn the_shared_part_is_filled_in_first() {
        let menu = opened("git c", found(4, 1, &["checkout", "cherry", "cherry-pick"]));
        assert_eq!(menu.shown_text(), typed("git che"));
        let list = menu.list();
        assert_eq!(list.shared_prefix, "che");
        assert_eq!(list.selected, None);
    }

    #[test]
    fn the_shared_part_is_lower_case_where_the_choices_differ() {
        let menu = opened("cd d", found(3, 1, &["Documents/", "docs/"]));
        assert_eq!(menu.shown_text(), typed("cd doc"));
    }

    #[test]
    fn moving_goes_around_the_list() {
        let mut menu = opened("c", found(0, 1, &["cat", "cd"]));
        menu.move_selection(MenuMove::Previous);
        assert_eq!(menu.shown_text(), typed("cd"));
        menu.move_selection(MenuMove::Next);
        assert_eq!(menu.shown_text(), typed("cat"));
        menu.move_selection(MenuMove::Next);
        assert_eq!(menu.list().selected, Some(1));
        assert_eq!(menu.text_without_choice(), typed("c"));
    }

    #[test]
    fn a_click_chooses_an_entry() {
        let mut menu = opened("c", found(0, 1, &["cat", "cd"]));
        menu.select(1);
        assert_eq!(menu.shown_text(), typed("cd"));
        menu.select(9);
        assert_eq!(menu.list().selected, None);
    }

    #[test]
    fn the_typed_text_is_never_shortened() {
        let menu = opened("GET", found(0, 3, &["Get-Item", "gem"]));
        assert_eq!(menu.shown_text(), typed("GET"));
    }
}
