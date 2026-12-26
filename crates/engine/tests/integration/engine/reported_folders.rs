use std::path::PathBuf;

use omegaterm_engine::contract::events::PaneEvent;
use omegaterm_engine::contract::shells::ShellId;

use super::pane_tester::{PaneTester, Plan};

const EXISTING_FOLDER: &str = r"C:\Windows";

fn reported_folders(tester: &PaneTester) -> Vec<PathBuf> {
    tester
        .pane_events()
        .into_iter()
        .filter_map(|event| match event {
            PaneEvent::FolderChanged(folder) => Some(folder),
            _ => None,
        })
        .collect()
}

#[test]
fn a_network_folder_in_the_output_never_becomes_the_folder_of_the_pane() {
    let tester = PaneTester::start(Plan::for_shell(ShellId::GitBash));
    tester.wait_for_output("$");
    for address in [
        "file:////localhost/C$/Windows",
        "file:///%5C%5Clocalhost/C$/Windows",
        "file:///%5Clocalhost/C$/Windows",
        "file:///%3F%3F/UNC/localhost/C$/Windows",
    ] {
        tester.enter(&format!(r"printf '\033]7;%s\007' '{address}'"));
    }
    tester.enter(r"printf '\033]7;file:///C:/Windows\007'");

    tester.wait_until("the folder of this computer is reported", |tester| {
        reported_folders(tester).contains(&EXISTING_FOLDER.into())
    });
    assert_eq!(reported_folders(&tester), [PathBuf::from(EXISTING_FOLDER)]);
}
