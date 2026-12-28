use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::{Rc, Weak};
use std::sync::Arc;

use gpui::{Context, EventEmitter, SharedString};
use omegaterm_engine::contract::agent_hooks::{AgentHook, AgentHookRequest};
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::colours::ColourPalette;
use omegaterm_engine::contract::identifiers::{PaneId, TabId};
use omegaterm_engine::contract::layout::TabBarMode;
use omegaterm_engine::contract::problems::SettingsProblem;
use omegaterm_engine::contract::remembered_state::RememberedState;
use omegaterm_engine::contract::requests::{PaneRequest, Request, VisiblePanes};
use omegaterm_engine::contract::settings::{Settings, SettingsRequest, UndoStep};
use omegaterm_engine::contract::shells::{Platform, ShellDescription};
use omegaterm_engine::contract::shortcuts::ShortcutAction;
use omegaterm_engine::contract::worktrees::RefusedRepository;
use omegaterm_engine::engine::SavedState;
use omegaterm_engine::folders::PersonalFolders;
use omegaterm_engine::settings::shortcuts::Shortcuts;
use omegaterm_engine::workspace::state::{NewPaneDefaults, Workspace};
use omegaterm_engine::workspace::tab_room::TabRoom;

use crate::alerts::notice_list::NoticeList;
use crate::alerts::permission::NotificationPermission;
use crate::app_zoom::AppZoom;
use crate::appearance::{Appearance, SystemLook};
use crate::command_palette::PaletteFilter;
use crate::window::update_stage::UpdateStage;

use super::agent_offers::BackgroundWork;
use super::arc_turn::{ArcTurn, PassingTime};
use super::command_palette::CommandPaletteState;
use super::engine_link::EngineLink;
use super::events::ApplicationEvent;
use super::feedback::ShownFeedback;
use super::first_start::FirstStartTips;
use super::naming_layouts::LayoutToName;
use super::open_list::OpenList;
use super::pane_state::PaneState;
use super::questions::Question;
use super::quitting::Departure;
use super::shell_choice::ShellChoice;
use super::shown_settings::ShownSettings;
use super::spoken::SpokenText;
use super::stored_layouts::StoredLayouts;
use super::system_link::SystemLink;
use super::worktrees::WorktreeWork;
use super::worktrees::folder_notice::FolderNotice;

pub struct ApplicationSetup {
    pub version: &'static str,
    pub engine: Rc<dyn EngineLink>,
    pub saved: SavedState,
    pub shells: Vec<ShellDescription>,
    pub platform: Platform,
    pub home: PathBuf,
    pub folders: PersonalFolders,
    pub system: Rc<dyn SystemLink>,
}

pub struct Application {
    pub(super) engine: Option<Rc<dyn EngineLink>>,
    pub(super) platform: Platform,
    pub(super) home: PathBuf,
    pub(super) folders: PersonalFolders,
    pub(super) system: Rc<dyn SystemLink>,
    pub(super) workspace: Workspace,
    pub(super) panes: HashMap<PaneId, PaneState>,
    pub(super) settings: Arc<Settings>,
    pub(super) shortcuts: Shortcuts,
    pub(super) settings_problems: Vec<SettingsProblem>,
    pub(super) next_undo: Option<UndoStep>,
    pub(super) version: &'static str,
    pub(super) shells: ShellChoice,
    pub(super) remembered: RememberedState,
    pub(super) agent_hooks: Vec<AgentHook>,
    pub(super) appearance: Appearance,
    pub(super) system_look: SystemLook,
    pub(super) question: Option<Question>,
    pub(super) feedback: Option<ShownFeedback>,
    pub(super) strip: StripSources,
    pub(super) shown_refusals: HashSet<RefusedRepository>,
    pub(super) is_window_narrow: bool,
    pub(super) room: Option<TabRoom>,
    pub(super) departure: Option<Departure>,
    pub(super) arc_turn: ArcTurn,
    pub(super) passing_time: Option<PassingTime>,
    pub(super) first_start_tips: Option<FirstStartTips>,
    pub(super) shown_settings: Option<ShownSettings>,
    pub(super) visible: VisiblePanes,
    pub(super) notices: NoticeList,
    pub(super) open_list: Option<OpenList>,
    pub(super) stored_layouts: StoredLayouts,
    pub(super) layout_to_name: Option<LayoutToName>,
    pub(super) worktrees: WorktreeWork,
    pub(super) command_palette: CommandPaletteState,
    pub(super) permission: NotificationPermission,
    pub(super) spoken: SpokenText,
    pub(super) agents: BackgroundWork,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct StripSources {
    pub asks_about_notifications: bool,
    pub update: UpdateStage,
    pub folder_notice: Option<FolderNotice>,
}

impl EventEmitter<ApplicationEvent> for Application {}

impl Application {
    pub fn new(setup: ApplicationSetup, cx: &mut Context<Self>) -> Self {
        let SavedState {
            settings,
            settings_problems,
            layout,
            remembered,
        } = setup.saved;
        let wanted_shell = settings.general.default_shell(setup.platform).clone();
        let shells = ShellChoice::new(wanted_shell, setup.shells);
        let restored = Workspace::restore(
            &layout,
            NewPaneDefaults {
                shell: shells.usable(),
                home: setup.home.clone(),
            },
        );
        let system_look = SystemLook::default();
        let mut application = Self {
            version: setup.version,
            engine: Some(setup.engine),
            platform: setup.platform,
            home: setup.home,
            folders: setup.folders,
            system: setup.system,
            workspace: restored.workspace.clone(),
            panes: HashMap::new(),
            shortcuts: Shortcuts::on(setup.platform, &settings),
            appearance: Appearance::new(&settings, system_look),
            settings,
            settings_problems,
            next_undo: None,
            shells,
            remembered,
            agent_hooks: Vec::new(),
            system_look,
            question: None,
            feedback: None,
            strip: StripSources::default(),
            shown_refusals: HashSet::new(),
            is_window_narrow: false,
            room: None,
            departure: None,
            arc_turn: ArcTurn::default(),
            passing_time: None,
            first_start_tips: None,
            shown_settings: None,
            visible: VisiblePanes::default(),
            notices: NoticeList::default(),
            open_list: None,
            stored_layouts: StoredLayouts::default(),
            layout_to_name: None,
            worktrees: WorktreeWork::default(),
            command_palette: CommandPaletteState::default(),
            permission: NotificationPermission::default(),
            spoken: SpokenText::default(),
            agents: BackgroundWork::default(),
        };
        application.take_step(restored, cx);
        application.note_missing_folders(layout.missing_folders(), cx);
        application.prepare_first_start(cx);
        application
    }

    pub(super) fn request(&self, request: Request) {
        if let Some(engine) = &self.engine {
            engine.request(request);
        }
    }

    pub fn sender_to(&self, pane: PaneId) -> impl Fn(PaneRequest) + 'static {
        let engine = self.engine.as_ref().map(Rc::downgrade);
        move |request| {
            send_while_open(engine.as_ref(), Request::Pane { pane, request });
        }
    }

    pub fn change_settings(&self, request: SettingsRequest) {
        self.request(Request::Settings(request));
    }

    pub fn change_agent_hook(&self, request: AgentHookRequest) {
        self.request(Request::AgentHooks(request));
    }

    pub fn agent_hooks(&self) -> &[AgentHook] {
        &self.agent_hooks
    }

    pub const fn workspace(&self) -> &Workspace {
        &self.workspace
    }

    pub const fn version(&self) -> &'static str {
        self.version
    }

    pub const fn settings(&self) -> &Arc<Settings> {
        &self.settings
    }

    pub const fn shortcuts(&self) -> &Shortcuts {
        &self.shortcuts
    }

    pub const fn platform(&self) -> Platform {
        self.platform
    }

    pub fn system(&self) -> Rc<dyn SystemLink> {
        Rc::clone(&self.system)
    }

    pub const fn is_window_narrow(&self) -> bool {
        self.is_window_narrow
    }

    pub const fn home(&self) -> &PathBuf {
        &self.home
    }

    pub const fn remembered(&self) -> &RememberedState {
        &self.remembered
    }

    pub const fn shells(&self) -> &ShellChoice {
        &self.shells
    }

    pub const fn appearance(&self) -> &Appearance {
        &self.appearance
    }

    pub const fn strip(&self) -> &StripSources {
        &self.strip
    }

    pub fn pane(&self, pane: PaneId) -> Option<&PaneState> {
        self.panes.get(&pane)
    }

    pub fn status_of(&self, pane: PaneId) -> Option<AgentStatus> {
        self.pane(pane).map(PaneState::status)
    }

    pub fn pane_title(&self, pane: PaneId) -> String {
        self.pane(pane).map(PaneState::title).unwrap_or_default()
    }

    pub fn keys_text(&self, action: ShortcutAction) -> Option<String> {
        self.shortcuts
            .keys_for(action)
            .map(|keys| keys.text(self.platform))
    }

    pub fn keys_text_that_acts(&self, action: ShortcutAction) -> Option<String> {
        self.shortcuts
            .keys_that_act(action)
            .map(|keys| keys.text(self.platform))
    }

    pub fn label_with_keys(&self, label: &str, action: ShortcutAction) -> SharedString {
        self.keys_text(action)
            .map_or_else(|| label.to_owned(), |keys| format!("{label} ({keys})"))
            .into()
    }

    pub fn short_folder_of(&self, pane: &PaneState) -> String {
        pane.short_folder(&self.home)
    }

    pub const fn next_undo(&self) -> Option<&UndoStep> {
        self.next_undo.as_ref()
    }

    pub fn settings_problems(&self) -> Vec<SettingsProblem> {
        self.settings_problems
            .iter()
            .cloned()
            .chain(self.shells.problem())
            .collect()
    }

    pub fn app_zoom(&self) -> AppZoom {
        AppZoom::of(&self.settings.look)
    }

    pub fn has_icon_only_tab_bar(&self) -> bool {
        match self.workspace.layout().tab_bar.mode {
            TabBarMode::Icons => true,
            TabBarMode::Open => false,
            TabBarMode::Automatic => self.is_window_narrow,
        }
    }

    pub fn waiting_agents(&self) -> usize {
        self.panes
            .values()
            .filter(|pane| pane.status() == AgentStatus::NeedsYou)
            .count()
    }

    pub const fn arc_turn(&self) -> ArcTurn {
        self.arc_turn
    }

    pub fn has_working_program(&self) -> bool {
        self.panes
            .values()
            .any(|pane| pane.status() == AgentStatus::Working)
    }

    pub fn shows_passing_time(&self) -> bool {
        let shows_agents = self.shows_palette_filter(PaletteFilter::Agents);
        self.panes.values().any(|pane| {
            let has_agent_row = shows_agents && pane.has_agent();
            has_agent_row || pane.status_since().is_some()
        })
    }

    pub fn palette_of_tab(&self, tab: TabId) -> ColourPalette {
        let changes = self.workspace.colour_changes_from_group_to_tab(tab);
        self.appearance.palette_with(changes)
    }

    pub fn palette_of_pane(&self, pane: PaneId) -> ColourPalette {
        self.workspace.tab_holding(pane).map_or_else(
            || self.appearance.palette().clone(),
            |tab| self.palette_of_tab(tab.id),
        )
    }
}

fn send_while_open(engine: Option<&Weak<dyn EngineLink>>, request: Request) {
    if let Some(engine) = engine.and_then(Weak::upgrade) {
        engine.request(request);
    }
}
