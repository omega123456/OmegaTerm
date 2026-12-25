use std::fs;
use std::sync::Arc;
use std::time::Duration;

use crossbeam_channel::{Receiver, unbounded};
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::layout::{Layout, TabBarLayout, TabBarMode};
use omegaterm_engine::contract::remembered_state::RememberRequest;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::settings::{SettingChange, Settings, SettingsRequest, ThemeName};
use omegaterm_engine::contract::stored_layouts::{
    LayoutsRequest, NamedLayout, SnapshotsRequest, StoredLayoutId,
};
use omegaterm_engine::engine::{Engine, EnginePlaces, EngineSetup, SavedState};
use omegaterm_engine::folders::{BundledFolders, PersonalFolders};
use tempfile::TempDir;

const LONGEST_WAIT: Duration = Duration::from_millis(1900);
const LAYOUT_WITH_TWO_TABS: &str = r#"
groups = []

[[tabs]]
id = 1
name = "one"
focused_pane = 1
splits.pane = { id = 1, shell = "zsh", folder = "/" }

[[tabs]]
id = 2
name = "two"
focused_pane = 2
splits.pane = { id = 2, shell = "zsh", folder = "/" }
"#;

struct OpenHome {
    engine: Engine,
    saved: SavedState,
    events: Receiver<Event>,
}

fn open(home: &TempDir) -> OpenHome {
    let (sender, events) = unbounded();
    let places = EnginePlaces {
        folders: PersonalFolders::in_home(home.path()),
        bundled: BundledFolders::of_current_program().unwrap(),
        rule_publisher: None,
    };
    let opened = Engine::open(
        places,
        Arc::new(move |event| {
            let _ = sender.send(event);
        }),
    )
    .unwrap();
    OpenHome {
        engine: opened.engine,
        saved: opened.saved,
        events,
    }
}

fn wait_for(events: &Receiver<Event>, is_awaited: impl Fn(&Event) -> bool) {
    while !is_awaited(&events.recv_timeout(LONGEST_WAIT).unwrap()) {}
}

#[test]
fn a_changed_setting_is_reported_and_comes_back_after_a_restart() {
    let home = TempDir::new().unwrap();
    let first = open(&home);
    let change = SettingsRequest::Change(SettingChange::Theme(ThemeName::Nord));

    first.engine.request(Request::Settings(change));

    wait_for(
        &first.events,
        |event| matches!(event, Event::SettingsChanged(settings) if settings.look.theme == ThemeName::Nord),
    );
    drop(first);
    assert_eq!(
        open(&home).saved.settings.look.theme,
        ThemeName::Nord,
        "the theme was not saved"
    );
}

#[test]
fn mistakes_in_the_settings_are_known_at_the_start() {
    let home = TempDir::new().unwrap();
    let folders = PersonalFolders::in_home(home.path());
    folders.create().unwrap();
    fs::write(folders.settings_file(), "fontsize = 14\n").unwrap();

    let problems = open(&home).saved.settings_problems;

    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].line, Some(1));
}

#[test]
fn a_saved_layout_comes_back_after_a_restart() {
    let home = TempDir::new().unwrap();
    let layout = Layout {
        tab_bar: TabBarLayout {
            width: 300.0,
            mode: TabBarMode::Icons,
        },
        ..Layout::default()
    };
    let first = open(&home);

    first.engine.request(Request::SaveLayout(layout.clone()));
    drop(first);

    assert_eq!(open(&home).saved.layout, layout);
}

#[test]
fn a_remembered_fact_is_reported_and_comes_back_after_a_restart() {
    let home = TempDir::new().unwrap();
    let first = open(&home);
    assert!(!first.saved.remembered.history_imported);

    first
        .engine
        .request(Request::Remember(RememberRequest::HistoryImported));

    wait_for(
        &first.events,
        |event| matches!(event, Event::RememberedStateChanged(state) if state.history_imported),
    );
    drop(first);
    assert!(open(&home).saved.remembered.history_imported);
}

#[test]
fn an_engine_without_saved_files_writes_no_layout() {
    let home = TempDir::new().unwrap();
    let folders = PersonalFolders::in_home(home.path());
    let engine = Engine::start(EngineSetup {
        folders: folders.clone(),
        bundled: BundledFolders::of_current_program().unwrap(),
        settings: Settings::default(),
        send_event: Arc::new(|_| {}),
    })
    .unwrap();

    engine.request(Request::SaveLayout(Layout::default()));
    drop(engine);

    assert!(!folders.layout_file().exists());
}

#[test]
fn saved_layouts_and_snapshots_come_back_after_a_restart() {
    let home = TempDir::new().unwrap();
    let first = open(&home);
    let id = StoredLayoutId::from_file_name("review");
    let save = LayoutsRequest::Save(NamedLayout {
        id: id.clone(),
        name: "Review".into(),
        layout: Layout::default(),
    });

    first.engine.request(Request::Layouts(save));
    first.engine.request(Request::Snapshots(
        SnapshotsRequest::Take(Layout::default()),
    ));
    drop(first);

    let second = open(&home);
    wait_for(
        &second.events,
        |event| matches!(event, Event::LayoutsChanged(layouts) if layouts[0].id == id),
    );
    wait_for(
        &second.events,
        |event| matches!(event, Event::SnapshotsChanged(snapshots) if snapshots.manual.len() == 1),
    );
}

#[test]
fn the_layout_of_yesterday_evening_becomes_the_first_snapshot_of_today() {
    let home = TempDir::new().unwrap();
    let folders = PersonalFolders::in_home(home.path());
    folders.create().unwrap();
    fs::write(folders.layout_file(), LAYOUT_WITH_TWO_TABS).unwrap();

    let opened = open(&home);

    wait_for(
        &opened.events,
        |event| matches!(event, Event::SnapshotsChanged(snapshots) if snapshots.daily.len() == 1),
    );
}
