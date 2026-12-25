use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, unbounded};
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::{Colour, ColourChanges};
use omegaterm_engine::contract::events::{Event, EventReceiver};
use omegaterm_engine::contract::layout::{
    ColourOwner, Layout, OwnColours, TabIcon, WindowPlacement,
};
use omegaterm_engine::contract::problems::Problem;
use omegaterm_engine::folders::PersonalFolders;
use omegaterm_engine::workspace::layout_file::{LayoutListeners, LayoutStore, OpenedLayout};
use omegaterm_engine::workspace::split_tree::{Edge, MOST_NESTED_SPLITS};
use omegaterm_engine::workspace::state::Workspace;
use tempfile::TempDir;

use super::support::{
    active_tab, focused, last_group, new_panes, new_workspace, split, tab_names, with_named_tabs,
};

const LONGEST_WAIT: Duration = Duration::from_millis(1900);
const SHORTEST_PAUSE: Duration = Duration::from_millis(900);
const PAUSE_BETWEEN_LOOKS: Duration = Duration::from_millis(5);

const LAYOUT_OF_VERSION_ONE: &str = r#"
active_tab = 2
groups = []

[tab_bar]
width = 248.0
mode = "automatic"

[[tabs]]
id = 1
name = "Terminal"
lists_panes = false
focused_pane = 1

[tabs.colors]

[tabs.splits.pane]
id = 1
shell = "zsh"
folder = "/"

[[tabs]]
id = 2
name = "Dev server"
lists_panes = false
focused_pane = 2

[tabs.colors]

[tabs.splits.pane]
id = 2
shell = "zsh"
folder = "/"
"#;

struct Home {
    folders: PersonalFolders,
    _files: TempDir,
}

struct Opened {
    layout: OpenedLayout,
    events: Receiver<Event>,
    earlier_layouts: Receiver<Layout>,
}

impl Home {
    fn new() -> Self {
        let files = TempDir::new().unwrap();
        let folders = PersonalFolders::in_home(files.path());
        folders.create().unwrap();
        Self {
            folders,
            _files: files,
        }
    }

    fn file(&self) -> PathBuf {
        self.folders.layout_file()
    }

    fn open(&self) -> Opened {
        let (sender, events) = unbounded();
        let receiver: EventReceiver = Arc::new(move |event| sender.send(event).unwrap());
        let (earlier_sender, earlier_layouts) = unbounded();
        let listeners = LayoutListeners {
            events: receiver,
            earlier_layouts: Box::new(move |layout| {
                let _ = earlier_sender.send(layout.clone());
            }),
        };
        Opened {
            earlier_layouts,
            layout: LayoutStore::open(&self.folders, listeners).unwrap(),
            events,
        }
    }

    fn saved_and_loaded(&self, layout: &Layout) -> Layout {
        let opened = self.open();
        opened.layout.store.save(layout.clone());
        drop(opened);
        self.open().layout.layout
    }
}

fn coloured(owner: ColourOwner, hex: u32) -> OwnColours {
    OwnColours {
        owner,
        colours: ColourChanges::from([(ColourRole::Background, Colour::from_hex(hex))]),
    }
}

fn workspace_with_everything() -> Workspace {
    let tabs = with_named_tabs(&["one", "naïve \"quotes\"\nand lines"]);
    let tab = active_tab(&tabs);
    let grouped = tabs.with_tab_in_new_group(tab);
    let group = last_group(&grouped);
    let two = split(&grouped, focused(&grouped), Edge::Right);
    let three = split(&two, focused(&two), Edge::Bottom);
    three
        .with_divider_moved(focused(&three), Edge::Top)
        .with_own_colours(coloured(ColourOwner::Group(group), 0x101010))
        .with_own_colours(coloured(ColourOwner::Tab(tab), 0x202020))
        .with_tab_icon(tab, Some(TabIcon::Database))
        .with_panes_listed(tab, true)
        .with_group_folded(group, true)
        .with_window(WindowPlacement {
            left: -5.5,
            top: 20.0,
            width: 1000.25,
            height: 700.0,
            is_maximised: true,
        })
}

#[test]
fn a_layout_with_groups_splits_and_colours_survives_saving_and_loading() {
    let home = Home::new();
    let workspace = workspace_with_everything();

    let loaded = home.saved_and_loaded(workspace.layout());

    assert_eq!(loaded, *workspace.layout());
    let restored = Workspace::restore(&loaded, new_panes()).workspace;
    assert_eq!(tab_names(&restored), tab_names(&workspace));
    assert_eq!(restored.all_panes().len(), workspace.all_panes().len());
    assert!(restored.layout().groups[0].is_folded);
    assert_eq!(
        restored.layout().groups[0].colors,
        workspace.layout().groups[0].colors
    );
}

#[test]
fn the_most_deeply_nested_layout_can_be_loaded_again() {
    let home = Home::new();
    let workspace = (0..MOST_NESTED_SPLITS).fold(new_workspace(), |workspace, _| {
        let equal = workspace.with_equal_panes(active_tab(&workspace));
        split(&equal, focused(&equal), Edge::Bottom)
    });

    assert_eq!(
        home.saved_and_loaded(workspace.layout()),
        *workspace.layout()
    );
}

#[test]
fn a_file_of_an_older_version_still_opens() {
    let home = Home::new();
    fs::write(home.file(), LAYOUT_OF_VERSION_ONE).unwrap();

    let opened = home.open();

    assert!(opened.events.is_empty());
    let restored = Workspace::restore(&opened.layout.layout, new_panes()).workspace;
    let named = restored.with_automatic_names(|_| Some("omegaTerm".into()));
    assert_eq!(tab_names(&restored), ["Terminal", "Dev server"]);
    assert_eq!(tab_names(&named), ["omegaTerm", "Dev server"]);
}

#[test]
fn a_missing_file_gives_an_empty_layout_without_a_problem() {
    let home = Home::new();
    let opened = home.open();

    assert_eq!(opened.layout.layout, Layout::default());
    assert!(opened.events.is_empty());
    assert!(!home.file().exists());
}

#[test]
fn a_damaged_file_is_kept_under_another_name_and_one_tab_opens() {
    let home = Home::new();
    let mut kept_names = Vec::new();
    for damaged in ["tabs = 5", "this is not a layout"] {
        fs::write(home.file(), damaged).unwrap();
        let opened = home.open();
        let Ok(Event::ProblemFound(Problem::DamagedLayoutKept { kept_as })) =
            opened.events.try_recv()
        else {
            panic!("the damage was not reported");
        };
        assert_eq!(fs::read_to_string(&kept_as).unwrap(), damaged);
        assert!(!home.file().exists());
        let step = Workspace::restore(&opened.layout.layout, new_panes());
        assert_eq!(step.panes_to_start.len(), 1);
        kept_names.push(kept_as);
    }
    assert_ne!(kept_names[0], kept_names[1]);
}

#[test]
fn a_file_that_is_no_text_counts_as_damaged() {
    let home = Home::new();
    fs::write(home.file(), b"\xff\xfe\x00").unwrap();

    let opened = home.open();

    assert_eq!(opened.layout.layout, Layout::default());
    assert_eq!(opened.events.len(), 1);
}

#[test]
fn changes_are_saved_together_about_a_second_after_the_first() {
    let home = Home::new();
    let opened = home.open();
    let workspace = new_workspace();
    let tab = active_tab(&workspace);
    let started = Instant::now();

    for name in ["one", "two", "three"] {
        let renamed = workspace.with_renamed_tab(tab, name);
        opened.layout.store.save(renamed.layout().clone());
    }
    while !home.file().exists() {
        assert!(started.elapsed() < LONGEST_WAIT, "nothing was saved");
        thread::sleep(PAUSE_BETWEEN_LOOKS);
    }

    assert!(started.elapsed() >= SHORTEST_PAUSE);
    assert!(fs::read_to_string(home.file()).unwrap().contains("three"));
}

#[test]
fn the_earlier_layout_is_passed_on_at_the_start_and_before_each_change() {
    let home = Home::new();
    let first = with_named_tabs(&["one"]).layout().clone();
    let second = with_named_tabs(&["two"]).layout().clone();
    home.saved_and_loaded(&first);
    let opened = home.open();
    assert_eq!(opened.earlier_layouts.try_recv().unwrap(), first);

    opened.layout.store.save(second);
    drop(opened.layout);

    assert_eq!(opened.earlier_layouts.recv().unwrap(), first);
    assert!(opened.earlier_layouts.recv().is_err());
}

#[test]
fn an_unchanged_layout_is_not_written() {
    let home = Home::new();
    let layout = workspace_with_everything().layout().clone();
    home.saved_and_loaded(&layout);
    let opened = home.open();
    fs::remove_file(home.file()).unwrap();

    opened.layout.store.save(layout);
    drop(opened);

    assert!(!home.file().exists());
}

#[test]
fn a_layout_that_cannot_be_saved_is_reported() {
    let home = Home::new();
    let opened = home.open();
    fs::remove_dir_all(home.folders.root()).unwrap();

    opened.layout.store.save(new_workspace().layout().clone());
    drop(opened.layout);

    assert!(matches!(
        opened.events.recv(),
        Ok(Event::ProblemFound(Problem::LayoutNotSaved { .. }))
    ));
}

#[cfg(unix)]
#[test]
fn a_damaged_file_that_cannot_be_moved_is_never_overwritten() {
    use std::os::unix::fs::PermissionsExt;

    const READ_ONLY: u32 = 0o500;
    const OWNER_ONLY: u32 = 0o700;
    let home = Home::new();
    fs::write(home.file(), "damaged").unwrap();
    let root = home.folders.root();
    fs::set_permissions(root, fs::Permissions::from_mode(READ_ONLY)).unwrap();
    let opened = home.open();
    fs::set_permissions(root, fs::Permissions::from_mode(OWNER_ONLY)).unwrap();

    opened.layout.store.save(new_workspace().layout().clone());
    drop(opened.layout);

    assert_eq!(fs::read_to_string(home.file()).unwrap(), "damaged");
    assert!(matches!(
        opened.events.recv(),
        Ok(Event::ProblemFound(Problem::LayoutNotSaved { .. }))
    ));
}
