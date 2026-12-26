use std::fs;
use std::path::Path;
use std::process::Command;

const FIRST_FILE: &str = "first-file";

pub fn git(folder: &Path, arguments: &[&str]) {
    let no_settings = folder.join(".git/no-settings");
    let answer = Command::new("git")
        .current_dir(folder)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", no_settings)
        .args([
            "-c",
            "user.name=robin",
            "-c",
            "user.email=robin@example.com",
        ])
        .args(["-c", "init.defaultBranch=main"])
        .args(arguments)
        .output()
        .unwrap();
    let problem = String::from_utf8_lossy(&answer.stderr);
    assert!(answer.status.success(), "{arguments:?}: {problem}");
}

pub fn commit(folder: &Path, message: &str) {
    git(
        folder,
        &["commit", "--quiet", "--allow-empty", "--message", message],
    );
}

pub fn create_repository(folder: &Path) {
    fs::create_dir_all(folder).unwrap();
    git(folder, &["init", "--quiet"]);
    fs::write(folder.join(FIRST_FILE), "one\n").unwrap();
    git(folder, &["add", "."]);
    commit(folder, "first");
}

pub fn change_first_file(folder: &Path) {
    fs::write(folder.join(FIRST_FILE), "one\ntwo\n").unwrap();
}

pub fn change_first_file_and_keep_its_size(folder: &Path) {
    fs::write(folder.join(FIRST_FILE), "two\n").unwrap();
}

pub fn clone_repository(original: &Path, copy: &Path) {
    let original = original.to_string_lossy();
    let folder = copy.parent().unwrap();
    git(
        folder,
        &["clone", "--quiet", &original, &copy.to_string_lossy()],
    );
}
