use std::fs;
use std::path::Path;

use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::repository_settings::names_a_program;
use tempfile::TempDir;

const ORDINARY_SETTINGS: &str = "[core]\n\trepositoryformatversion = 0\n\
    \tworktree = ../elsewhere\n[remote \"origin\"]\n\turl = //host/share\n";
const BOTH_PLATFORMS: [Platform; 2] = [Platform::Mac, Platform::Windows];
const SETTINGS_THAT_NAME_A_PROGRAM: [&str; 6] = [
    "[filter \"x\"]\n\tclean = run\n",
    "[FILTER.x]\n\tclean = run\n",
    "[core] bare = false [filter \"x\"] clean = run\n",
    "[include]\n\tpath = other\n",
    "[includeIf \"gitdir:~/\"]\n\tpath = other\n",
    "\u{feff}[core]\n[Filter \"x\"]\n",
];
const SETTINGS_THAT_NAME_ANOTHER_COMPUTER: [&str; 6] = [
    "[core]\n\tworktree = //host/share\n",
    "[core]\n\tattributesFile = \"\\\\\\\\host\\\\share\\\\file\"\n",
    "[core]\n\texcludesfile = \\\n\"//host/share\"\n",
    "[core] worktree = \\\\\\\\??\\\\UNC\\\\host\\\\share\n",
    "[core]\n\texcludesFile = :(optional)//host/share\n",
    "# \\\n[core] worktree = //host/share\n",
];

fn write_repository(repository: &Path, settings: &str) {
    fs::create_dir_all(repository.join("objects/info")).unwrap();
    fs::write(repository.join("HEAD"), "ref: refs/heads/main\n").unwrap();
    fs::write(repository.join("config"), settings).unwrap();
}

fn folder_with_settings(settings: &str) -> TempDir {
    let files = TempDir::new().unwrap();
    write_repository(&files.path().join(".git"), settings);
    files
}

fn write_alternates(folder: &Path, places: &str) {
    fs::write(folder.join(".git/objects/info/alternates"), places).unwrap();
}

fn folder_with_a_worktree(main_settings: &str) -> TempDir {
    let files = TempDir::new().unwrap();
    let main_repository = files.path().join("main/.git");
    let own_repository = main_repository.join("worktrees/other");
    let other = files.path().join("other");
    write_repository(&main_repository, main_settings);
    fs::create_dir_all(&own_repository).unwrap();
    fs::write(own_repository.join("HEAD"), "ref: refs/heads/other\n").unwrap();
    fs::write(own_repository.join("commondir"), "../..\n").unwrap();
    fs::create_dir_all(&other).unwrap();
    let pointer = format!("gitdir: {}\n", own_repository.display());
    fs::write(other.join(".git"), pointer).unwrap();
    files
}

#[test]
fn an_ordinary_clone_names_no_program() {
    let files = folder_with_settings(ORDINARY_SETTINGS);

    assert!(!names_a_program(files.path(), Platform::Mac));
}

#[test]
fn a_filter_or_an_include_is_found_however_it_is_written() {
    for settings in SETTINGS_THAT_NAME_A_PROGRAM {
        let files = folder_with_settings(settings);

        assert!(
            names_a_program(files.path(), Platform::Mac),
            "for {settings:?}"
        );
    }
}

#[test]
fn settings_that_are_no_text_are_refused() {
    let files = folder_with_settings("");
    fs::write(files.path().join(".git/config"), b"[core]\n\xff").unwrap();

    assert!(names_a_program(files.path(), Platform::Mac));
}

#[test]
fn the_settings_of_the_working_folder_alone_are_read_too() {
    let files = folder_with_settings(ORDINARY_SETTINGS);
    let own_settings = files.path().join(".git/config.worktree");
    fs::write(own_settings, "[filter \"x\"]\n").unwrap();

    assert!(names_a_program(files.path(), Platform::Mac));
}

#[test]
fn a_worktree_has_the_settings_of_its_main_repository() {
    let files = folder_with_a_worktree("[filter \"x\"]\n");

    assert!(names_a_program(&files.path().join("other"), Platform::Mac));
}

#[test]
fn an_ordinary_worktree_names_no_program() {
    let files = folder_with_a_worktree(ORDINARY_SETTINGS);

    for platform in BOTH_PLATFORMS {
        assert!(
            !names_a_program(&files.path().join("other"), platform),
            "for {platform:?}"
        );
    }
}

#[test]
fn a_git_file_that_is_no_text_is_refused_though_its_lossy_path_is_harmless() {
    let files = TempDir::new().unwrap();
    write_repository(&files.path().join("place\u{fffd}"), ORDINARY_SETTINGS);
    fs::write(files.path().join(".git"), b"gitdir: place\xff\n").unwrap();

    for platform in BOTH_PLATFORMS {
        assert!(names_a_program(files.path(), platform), "for {platform:?}");
    }
}

#[test]
fn a_git_file_that_is_no_text_is_not_passed_over_for_a_repository_above() {
    let files = folder_with_settings(ORDINARY_SETTINGS);
    let inner = files.path().join("inner");
    fs::create_dir(&inner).unwrap();
    fs::write(inner.join(".git"), b"gitdir: place\xff\n").unwrap();

    for platform in BOTH_PLATFORMS {
        assert!(names_a_program(&inner, platform), "for {platform:?}");
    }
}

#[test]
fn a_commondir_file_that_is_no_text_is_refused() {
    let files = folder_with_a_worktree(ORDINARY_SETTINGS);
    let main_repository = files.path().join("main/.git");
    write_repository(&main_repository.join("shared\u{fffd}"), ORDINARY_SETTINGS);
    let commondir = main_repository.join("worktrees/other/commondir");
    fs::write(commondir, b"../../shared\xff\n").unwrap();

    for platform in BOTH_PLATFORMS {
        assert!(
            names_a_program(&files.path().join("other"), platform),
            "for {platform:?}"
        );
    }
}

#[test]
fn the_repository_that_git_reads_is_checked_when_its_name_ends_with_a_space() {
    let files = TempDir::new().unwrap();
    write_repository(&files.path().join("place"), ORDINARY_SETTINGS);
    write_repository(&files.path().join("place "), "[filter \"x\"]\n");
    fs::write(files.path().join(".git"), "gitdir: place \n").unwrap();

    assert!(names_a_program(files.path(), Platform::Mac));
}

#[test]
fn a_folder_that_could_be_a_repository_itself_is_checked_too() {
    let files = folder_with_settings(ORDINARY_SETTINGS);
    write_repository(files.path(), "[filter \"x\"]\n");

    assert!(names_a_program(files.path(), Platform::Mac));
}

#[test]
fn a_folder_of_settings_in_a_project_is_no_reason_to_refuse_it() {
    let files = folder_with_settings(ORDINARY_SETTINGS);
    fs::create_dir(files.path().join("config")).unwrap();

    assert!(!names_a_program(files.path(), Platform::Mac));
}

#[test]
fn a_place_on_another_computer_is_refused_on_windows_only() {
    for settings in SETTINGS_THAT_NAME_ANOTHER_COMPUTER {
        let files = folder_with_settings(settings);

        assert!(
            names_a_program(files.path(), Platform::Windows),
            "for {settings:?}"
        );
        assert!(
            !names_a_program(files.path(), Platform::Mac),
            "for {settings:?}"
        );
    }
}

#[test]
fn other_objects_on_another_computer_are_refused_on_windows() {
    for places in ["//host/share\n", "\\\\host\\share\n", "\"//host/share\"\n"] {
        let files = folder_with_settings(ORDINARY_SETTINGS);
        write_alternates(files.path(), places);

        assert!(
            names_a_program(files.path(), Platform::Windows),
            "for {places:?}"
        );
    }
}

#[test]
fn other_objects_that_name_further_objects_are_refused_on_windows() {
    let files = folder_with_settings(ORDINARY_SETTINGS);
    write_alternates(files.path(), "# nearby\n../../other\n");
    assert!(!names_a_program(files.path(), Platform::Windows));

    let further = files.path().join(".git/other/info");
    fs::create_dir_all(&further).unwrap();
    fs::write(further.join("alternates"), "elsewhere\n").unwrap();
    write_alternates(files.path(), "../other\n");

    assert!(names_a_program(files.path(), Platform::Windows));
}
