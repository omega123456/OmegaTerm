use std::path::PathBuf;
use std::sync::Arc;

use omegaterm_app::actions::run_shortcut;
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::input::KeyAction;
use omegaterm_engine::contract::project_commands::{
    ProjectCommandSource, ProjectCommandsAvailability, ProjectCommandsEvent, ProjectCommandsQuery,
    ProjectCommandsRequest, ProjectCommandsResult, ProjectCommandsRound, ProjectCommandsSnapshot,
};
use omegaterm_engine::contract::requests::{PaneRequest, Request};
use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::support::window_tester::{AccessibleElement, WindowTester};

pub const PALETTE: &str = "command-palette-list";
pub const ROWS: &str = "command-palette-rows";
pub const SEARCH: &str = "Find a pane, action or command";
const ROW_ID: &str = "palette-row-";
pub const NEW_TABS_ON_A_MAC: [&str; 3] = ["New zsh tab", "New bash tab", "New fish tab"];
pub const SETTINGS_PAGES: [&str; 6] = [
    "Settings: General",
    "Settings: Look",
    "Settings: Prompt",
    "Settings: Keys",
    "Settings: Mouse",
    "Settings: Alerts",
];

pub struct ReadProject {
    pub availability: ProjectCommandsAvailability,
    pub has_draft: bool,
}

impl ReadProject {
    pub fn with(sources: Vec<ProjectCommandSource>) -> Self {
        Self {
            availability: ProjectCommandsAvailability::Available(ProjectCommandsResult {
                sources,
                notices: Vec::new(),
            }),
            has_draft: false,
        }
    }

    pub fn beside_a_draft(self) -> Self {
        Self {
            has_draft: true,
            ..self
        }
    }
}

pub fn open_palette(window: &mut WindowTester<'_>) {
    window.press_shortcut(ShortcutAction::CommandPalette);
    assert!(window.is_on_screen(PALETTE));
}

pub fn open_project_filter(window: &mut WindowTester<'_>) {
    run(ShortcutAction::ProjectCommands, window);
    assert!(window.is_on_screen(PALETTE));
}

pub fn run(action: ShortcutAction, window: &mut WindowTester<'_>) {
    window.change(|application, cx| run_shortcut(application, action, cx));
}

pub fn folder_of(pane: PaneId, window: &WindowTester<'_>) -> PathBuf {
    window.workspace().pane(pane).unwrap().folder.clone()
}

pub fn latest_query(window: &WindowTester<'_>) -> ProjectCommandsQuery {
    let requests = window.requests.all().into_iter().rev();
    requests
        .filter_map(|request| match request {
            Request::ProjectCommands(ProjectCommandsRequest::Read(query)) => Some(query),
            _ => None,
        })
        .next()
        .expect("the palette asked for project commands")
}

pub fn deliver(project: ReadProject, window: &mut WindowTester<'_>) -> ProjectCommandsRound {
    let query = latest_query(window);
    let snapshot = ProjectCommandsSnapshot {
        pane: query.pane,
        shell: query.shell,
        project_root: query.folder.clone(),
        folder: query.folder,
        has_draft: project.has_draft,
        availability: project.availability,
    };
    window.receive(Event::ProjectCommands(ProjectCommandsEvent::Read {
        round: query.round,
        snapshot: Arc::new(snapshot),
    }));
    query.round
}

fn row_elements(window: &mut WindowTester<'_>) -> Vec<AccessibleElement> {
    let elements = window.accessible_elements().into_iter();
    elements
        .filter(|element| element.id().contains(ROW_ID))
        .collect()
}

pub fn rows(window: &mut WindowTester<'_>) -> Vec<String> {
    let mut rows = row_elements(window);
    rows.sort_by_key(row_number);
    rows.iter().map(|row| row.label().to_owned()).collect()
}

fn row_number(row: &AccessibleElement) -> usize {
    let after_prefix = row.id().rsplit(ROW_ID).next().unwrap();
    let digits = after_prefix.chars().take_while(char::is_ascii_digit);
    digits.collect::<String>().parse().unwrap()
}

pub fn names(window: &mut WindowTester<'_>) -> Vec<String> {
    let rows = rows(window).into_iter();
    rows.map(|row| row.split(", ").next().unwrap().to_owned())
        .collect()
}

pub fn selected_row(window: &mut WindowTester<'_>) -> Option<String> {
    let rows = row_elements(window);
    rows.iter()
        .find(|row| *row.state("selected") == true)
        .map(|row| row.label().to_owned())
}

pub fn position_of(name: &str, window: &mut WindowTester<'_>) -> usize {
    let names = names(window);
    names
        .iter()
        .position(|shown| shown == name)
        .unwrap_or_else(|| panic!("{name} is not among {names:?}"))
}

pub fn click_row(name: &str, window: &mut WindowTester<'_>) {
    let position = position_of(name, window);
    window.click(&format!("{ROW_ID}{position}"));
}

pub fn search_and_choose(name: &str, window: &mut WindowTester<'_>) {
    window.type_instead(name);
    let selected = selected_row(window).unwrap_or_default();
    assert!(selected.starts_with(name), "{selected} instead of {name}");
    window.press("enter");
}

pub fn chosen_filter(window: &mut WindowTester<'_>) -> String {
    let elements = window.accessible_elements();
    let chosen = elements.iter().find(|element| {
        element.id().contains("palette-filter-") && *element.state("selected") == true
    });
    let label = chosen.unwrap().label();
    label.split(", ").next().unwrap().to_owned()
}

pub fn has_text(text: &str, window: &mut WindowTester<'_>) -> bool {
    let elements = window.accessible_elements();
    elements.iter().any(|element| element.label() == text)
}

pub fn rename_shown_tab(name: &'static str, window: &mut WindowTester<'_>) {
    let tab = window.shown_tab().id;
    window.change(|application, cx| {
        application.change_with(|workspace| workspace.with_renamed_tab(tab, name), cx);
    });
}

pub fn open_named_tab(name: &'static str, window: &mut WindowTester<'_>) -> PaneId {
    window.change(Application::open_default_tab);
    rename_shown_tab(name, window);
    window.focused_pane()
}

pub fn shells_of_panes(window: &WindowTester<'_>) -> Vec<ShellId> {
    let workspace = window.workspace();
    let panes = workspace.all_panes().into_iter();
    panes
        .map(|pane| workspace.pane(pane).unwrap().shell.clone())
        .collect()
}

pub fn types_into_a_pane(request: &Request) -> bool {
    let Request::Pane { request, .. } = request else {
        return false;
    };
    match request {
        PaneRequest::PressKey(press) => press.action != KeyAction::Release,
        PaneRequest::TypeText(_) | PaneRequest::Paste(_) => true,
        _ => false,
    }
}
