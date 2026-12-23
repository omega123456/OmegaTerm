use omegaterm_engine::shells::names::{ShellNames, quoted_for_fish, quoted_for_posix};

#[test]
fn records_are_read_without_private_and_unusable_names() {
    let records = "ngreet\0nomegaterm_ready\0n-option\0na/b\0n\0vPATH=/usr/bin:/bin\0vEMPTY=\0\
                   vMULTI=one\ntwo=2\0vPWD=/tmp\0vXDG_DATA_HOME=/x\0vfish_history=x\0vBAD-NAME=1\0junk";
    let names = ShellNames::from_records(records);

    assert_eq!(names.commands.into_iter().collect::<Vec<_>>(), ["greet"]);
    let variables: Vec<_> = names.variables.into_iter().collect();
    assert_eq!(
        variables,
        [
            ("EMPTY".into(), String::new()),
            ("MULTI".into(), "one\ntwo=2".into()),
            ("PATH".into(), "/usr/bin:/bin".into()),
        ]
    );
}

#[test]
fn only_differences_are_passed_on() {
    let earlier = ShellNames::from_records("ngone\0nkept\0vGONE=1\0vCHANGED=old\0vSAME=1");
    let later = ShellNames::from_records("nkept\0nnew\0nalso new\0vCHANGED=it's\\new\0vSAME=1");

    assert_eq!(
        later.fish_script_after(&earlier),
        "set -e GONE\n\
         set -gx CHANGED 'it\\'s\\\\new'\n\
         omegaterm_remove_name 'gone'\n\
         omegaterm_add_names 'also new' 'new'\n"
    );
    assert_eq!(later.fish_script_after(&later), "");
}

#[test]
fn commands_that_are_programs_are_left_out_in_any_case() {
    let mut names = ShellNames::from_records("nsort\0nGet-Item\0nnpm");
    names.leave_out_commands(&["Sort".into(), "git".into()]);
    assert_eq!(
        names.commands.into_iter().collect::<Vec<_>>(),
        ["Get-Item", "npm"]
    );
}

#[test]
fn quotes_are_escaped_for_each_shell() {
    assert_eq!(quoted_for_fish(r"a'b\"), r"'a\'b\\'");
    assert_eq!(quoted_for_posix("a'b"), r"'a'\''b'");
}

#[test]
fn many_new_commands_are_learned_in_steps() {
    let known = ShellNames::from_records("nkept\0nremoved\0");
    let wanted = ShellNames::from_records("nkept\0nnew1\0nnew2\0nnew3\0vNAME=value\0");

    let first = known.step_towards(&wanted, 2);
    let commands: Vec<&str> = first.commands.iter().map(String::as_str).collect();
    assert_eq!(commands, ["kept", "new1", "new2"]);
    assert_eq!(first.variables, wanted.variables);
    assert_eq!(first.step_towards(&wanted, 2), wanted);
}
