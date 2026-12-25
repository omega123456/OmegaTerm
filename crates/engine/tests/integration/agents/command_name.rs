use omegaterm_engine::agents::command_name::program_name;

fn assert_named(command: &str, name: &str) {
    assert_eq!(program_name(command).as_deref(), Some(name), "{command}");
}

fn assert_unnamed(command: &str) {
    assert_eq!(program_name(command), None, "{command}");
}

#[test]
fn a_command_is_named_after_its_program_without_arguments() {
    assert_named("cargo build --release", "cargo");
    assert_named("g++ main.cpp", "g++");
    assert_named("\n\nmake\nmake install", "make");
    assert_named("Get-ChildItem -Recurse", "Get-ChildItem");
}

#[test]
fn a_program_with_a_path_is_named_without_its_folder() {
    assert_named("./scripts/deploy.sh now", "deploy.sh");
    assert_named("~/bin/sync", "sync");
    assert_named(r"C:\tools\build.exe all", "build.exe");
}

#[test]
fn values_set_before_the_program_are_left_out() {
    assert_named("TOKEN=hunter2 cargo publish", "cargo");
    assert_named("A=1 B=/tmp/x make", "make");
}

#[test]
fn a_command_that_could_show_a_secret_has_no_name() {
    assert_unnamed("TOKEN='my secret phrase' cargo publish");
    assert_unnamed("TOKEN=$(pass show work) cargo publish");
    assert_unnamed(r"TOKEN=my\ secret cargo publish");
    assert_unnamed("$env:TOKEN='secret'; cargo publish");
    assert_unnamed("\"/my folder/secret plan\" run");
}

#[test]
fn a_command_that_is_kept_out_of_the_history_has_no_name() {
    assert_unnamed(" cargo publish");
}

#[test]
fn a_command_without_a_program_has_no_name() {
    assert_unnamed("");
    assert_unnamed("\n");
    assert_unnamed("TOKEN=hunter2");
    assert_unnamed(". ./settings.sh");
}
