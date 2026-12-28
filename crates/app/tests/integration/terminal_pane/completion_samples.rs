use omegaterm_engine::contract::settings::{LookSettings, Settings};
use omegaterm_engine::contract::snapshot::{Completion, CompletionList, PaneSnapshot};

use super::snapshots::output_and_command_line;

pub fn with_completions(output_rows: usize, names: &[&str]) -> PaneSnapshot {
    let rows = vec!["output"; output_rows];
    let mut snapshot = output_and_command_line(&rows, "git ch");
    let entries = names.iter().map(|name| Completion {
        text: (*name).into(),
        description: None,
    });
    let list = CompletionList {
        entries: entries.collect(),
        selected: Some(0),
        shared_prefix: "ch".into(),
    };
    snapshot.command_line.as_mut().unwrap().completions = Some(list);
    snapshot
}

pub fn settings_without_pane_padding() -> Settings {
    let look = LookSettings {
        pane_padding: 0,
        ..LookSettings::default()
    };
    Settings {
        look,
        ..Settings::default()
    }
}
