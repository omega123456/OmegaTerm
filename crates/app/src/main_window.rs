use gpui::{
    AnyElement, App, AppContext as _, Context, DragMoveEvent, Entity, FocusHandle, Focusable as _,
    InteractiveElement as _, IntoElement, KeyDownEvent, Keystroke, ParentElement as _, Render,
    Styled as _, Subscription, Task, TitlebarOptions, Window, WindowHandle, WindowOptions, div, px,
    relative,
};
use gpui_component::live_region::LiveRegion;
use gpui_component::{Root, TitleBar, WindowExt as _};
use omegaterm_engine::contract::requests::VisiblePanes;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::actions::{
    leaves_the_pane, pressed_action, recorded_keys, run_shortcut, tries_control_paste,
};
use crate::agent_overview::AgentOverview;
use crate::alerts::alert_centre::AlertCentre;
use crate::alerts::bell_list::BellList;
use crate::app_zoom::sized;
use crate::appearance::{SystemLook, follow_reduced_motion};
use crate::application::events::{ApplicationEvent, WantedMenu};
use crate::application::open_list::OpenList;
use crate::application::spoken::SpokenText;
use crate::application::state::Application;
use crate::application::window_placement::{
    RestoredWindow, SMALLEST_WINDOW_SIZE, placement_of, restored_window,
};
use crate::command_palette::CommandPalette;
use crate::panes::split_view::SplitView;
use crate::settings_panel::SettingsPanel;
use crate::stored_layouts::layouts_list::LayoutsList;
use crate::stored_layouts::name_dialog::NameDialog;
use crate::stored_layouts::snapshots_list::SnapshotsList;
use crate::tab_bar::TabBar;
use crate::tab_bar::dragging::DraggedTabBarEdge;
use crate::window::dialogs::show_question;
use crate::window::feedback_pill::feedback_pill;
use crate::window::held_enter::{
    HearsReleasedEnter as _, finish_pressing_enter, is_ignored_enter,
    is_new_press_of_an_ignored_enter,
};
use crate::window::in_window::InWindow;
use crate::window::list_wheel::whole_notches_for_lists;
use crate::window::menus::OpenMenu;
use crate::window::revealing::reveal_after;
use crate::window::staying::TouchOfMessage;
use crate::window::system_buttons::place_of_system_buttons;
use crate::window::title_bar::title_bar;
use crate::window::worktree_dialog::WorktreeDialog;
use crate::window::worktree_list_dialog::WorktreeListDialog;

const WINDOW_TITLE: &str = "omegaTerm";
const NARROW_WINDOW_WIDTH: f32 = 720.0;
const TEXT_SIZE: f32 = 13.0;
const LINE_HEIGHT: f32 = 1.375;

enum PressedCommand {
    LeaveThePane,
    Shortcut(ShortcutAction),
    ControlPaste,
}

struct FloatingLists {
    notices: Entity<BellList>,
    agents: Entity<AgentOverview>,
    command_palette: Entity<CommandPalette>,
    layouts: Entity<LayoutsList>,
    snapshots: Entity<SnapshotsList>,
}

impl FloatingLists {
    fn drawn(&self, list: OpenList) -> AnyElement {
        match list {
            OpenList::Notices => self.notices.clone().into_any_element(),
            OpenList::Agents => self.agents.clone().into_any_element(),
            OpenList::CommandPalette => self.command_palette.clone().into_any_element(),
            OpenList::Layouts => self.layouts.clone().into_any_element(),
            OpenList::Snapshots => self.snapshots.clone().into_any_element(),
        }
    }

    fn focus(&self, list: OpenList, place: InWindow<'_, '_, MainWindow>) {
        let InWindow { window, cx } = place;
        let target = match list {
            OpenList::Notices => self.notices.focus_handle(cx),
            OpenList::Layouts => self.layouts.focus_handle(cx),
            OpenList::Snapshots => self.snapshots.focus_handle(cx),
            OpenList::Agents => {
                self.agents
                    .update(cx, |agents, cx| agents.take_focus(window, cx));
                return;
            }
            OpenList::CommandPalette => {
                self.command_palette
                    .update(cx, |palette, cx| palette.take_focus(window, cx));
                return;
            }
        };
        window.focus(&target, cx);
    }
}

pub struct MainWindow {
    application: Entity<Application>,
    tab_bar: Entity<TabBar>,
    split_view: Entity<SplitView>,
    menu: Option<OpenMenu>,
    settings_panel: Option<Entity<SettingsPanel>>,
    worktree_list_dialog: Option<Entity<WorktreeListDialog>>,
    reopen_focus: FocusHandle,
    alert_centre: Entity<AlertCentre>,
    lists: FloatingLists,
    reported_panes: VisiblePanes,
    _subscriptions: Vec<Subscription>,
}

pub fn open(
    application: &Entity<Application>,
    cx: &mut App,
) -> Task<anyhow::Result<WindowHandle<Root>>> {
    let state = application.read(cx);
    let RestoredWindow { bounds, display } = restored_window(state.workspace().layout().window, cx);
    let window_background = state.appearance().window_background();
    let options = WindowOptions {
        window_bounds: Some(bounds),
        display_id: display.map(|display| display.id()),
        window_min_size: Some(SMALLEST_WINDOW_SIZE),
        window_background,
        titlebar: Some(TitlebarOptions {
            traffic_light_position: Some(place_of_system_buttons(state.app_zoom())),
            ..TitleBar::title_bar_options()
        }),
        ..TitleBar::window_options()
    };
    let application = application.clone();
    cx.open_window(options, move |window, cx| {
        window.set_window_title(WINDOW_TITLE);
        window_content(&application, window, cx)
    })
}

pub fn window_content(
    application: &Entity<Application>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<Root> {
    let main_window = cx.new(|cx| MainWindow::new(application, window, cx));
    cx.new(|cx| Root::new(main_window, window, cx))
}

impl MainWindow {
    pub fn new(
        application: &Entity<Application>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let tab_bar = cx.new(|cx| TabBar::new(application.clone(), window, cx));
        let split_view = cx.new(|cx| SplitView::new(application, window, cx));
        let reopen_focus = cx.focus_handle().tab_stop(true);
        let mut subscriptions = Self::follow_window(window, cx);
        subscriptions.extend(Self::follow_keyboard_in_feedback(&reopen_focus, window, cx));
        subscriptions.extend(Self::follow_application(application, window, cx));
        Self::ask_before_the_window_closes(application, window, cx);
        let mut main_window = Self {
            application: application.clone(),
            tab_bar,
            split_view,
            menu: None,
            settings_panel: None,
            worktree_list_dialog: None,
            reopen_focus,
            alert_centre: cx.new(|cx| AlertCentre::new(application, window, cx)),
            lists: FloatingLists {
                notices: cx.new(|cx| BellList::new(application, window, cx)),
                agents: cx.new(|cx| AgentOverview::new(application, window, cx)),
                command_palette: cx.new(|cx| CommandPalette::new(application, window, cx)),
                layouts: cx.new(|cx| LayoutsList::new(application, window, cx)),
                snapshots: cx.new(|cx| SnapshotsList::new(application, cx)),
            },
            reported_panes: VisiblePanes::default(),
            _subscriptions: subscriptions,
        };
        main_window.use_system_look(window, cx);
        main_window.apply_appearance(window, cx);
        main_window.note_size(window, cx);
        main_window.type_in_the_pane(window, cx);
        main_window
    }

    fn follow_window(window: &mut Window, cx: &mut Context<Self>) -> Vec<Subscription> {
        vec![
            cx.observe_window_bounds(window, Self::note_size),
            cx.observe_window_appearance(window, Self::use_system_look),
            cx.observe_window_activation(window, |main_window, window, cx| {
                follow_reduced_motion(cx);
                main_window.report_visible_panes(window, cx);
                cx.notify();
            }),
            listen_to_keys(window, cx),
            cx.observe_keystrokes(|_, event, window, cx| {
                reveal_after(&event.keystroke.key, window, cx);
            }),
        ]
    }

    fn follow_keyboard_in_feedback(
        reopen_focus: &FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> [Subscription; 2] {
        [
            cx.on_focus(reopen_focus, window, |main_window, _, cx| {
                main_window.note_touched_feedback(TouchOfMessage::Keyboard(true), cx);
            }),
            cx.on_blur(reopen_focus, window, |main_window, _, cx| {
                main_window.note_touched_feedback(TouchOfMessage::Keyboard(false), cx);
            }),
        ]
    }

    fn note_touched_feedback(&self, touch: TouchOfMessage, cx: &mut Context<Self>) {
        self.application.update(cx, |application, cx| {
            application.note_touched_feedback(touch, cx);
        });
    }

    fn follow_application(
        application: &Entity<Application>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> [Subscription; 2] {
        [
            cx.observe_in(
                application,
                window,
                |main_window, application, window, cx| {
                    application.update(cx, Application::keep_time);
                    main_window.report_visible_panes(window, cx);
                    main_window.let_times_in_dialogs_pass(window, cx);
                    main_window.open_or_close_settings(window, cx);
                    cx.notify();
                },
            ),
            cx.subscribe_in(application, window, |main_window, _, event, window, cx| {
                main_window.receive(event, InWindow { window, cx });
            }),
        ]
    }

    fn ask_before_the_window_closes(application: &Entity<Application>, window: &Window, cx: &App) {
        let application = application.clone();
        window.on_window_should_close(cx, move |_, cx| {
            application.update(cx, Application::quit_when_agreed);
            false
        });
    }

    fn receive(&mut self, event: &ApplicationEvent, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        match event {
            ApplicationEvent::MenuWanted(wanted) => {
                self.open_menu(*wanted, InWindow { window, cx });
            }
            ApplicationEvent::KeyboardWantedInPane => self.close_menu(cx),
            ApplicationEvent::SettingsShown => self.focus_settings(window, cx),
            ApplicationEvent::KeyboardWantedInList(list) => {
                self.close_menu(cx);
                self.lists.focus(*list, InWindow { window, cx });
            }
            ApplicationEvent::LayoutNameWanted => {
                self.close_menu(cx);
                window.close_all_dialogs(cx);
                NameDialog::show(&self.application, window, cx);
            }
            ApplicationEvent::WorktreeNameWanted => {
                self.close_menu(cx);
                window.close_all_dialogs(cx);
                WorktreeDialog::show(&self.application, window, cx);
            }
            ApplicationEvent::WorktreeListWanted => {
                let view = cx.new(|cx| WorktreeListDialog::new(&self.application, window, cx));
                self.worktree_list_dialog = Some(view);
                self.show_worktree_list(InWindow { window, cx });
            }
            ApplicationEvent::WorktreeListBack => self.show_worktree_list(InWindow { window, cx }),
            ApplicationEvent::WorktreeDialogDone => {
                self.worktree_list_dialog = None;
                window.close_all_dialogs(cx);
            }
            ApplicationEvent::QuestionAsked => self.show_question(window, cx),
            ApplicationEvent::AppearanceChanged => {
                self.apply_appearance(window, cx);
                self.note_size(window, cx);
            }
            ApplicationEvent::ReadyToQuit => cx.quit(),
            ApplicationEvent::ReadyToRestart => cx.restart(),
            _ => {}
        }
    }

    fn focus_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_menu(cx);
        self.open_or_close_settings(window, cx);
        let Some(panel) = &self.settings_panel else {
            return;
        };
        let panel = panel.focus_handle(cx);
        if !panel.contains_focused(window, cx) {
            window.focus(&panel, cx);
        }
    }

    fn open_or_close_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let is_wanted = self.application.read(cx).settings_page().is_some();
        if !is_wanted {
            self.settings_panel = None;
            return;
        }
        if self.settings_panel.is_none() {
            let panel = cx.new(|cx| SettingsPanel::new(&self.application, window, cx));
            self.settings_panel = Some(panel);
        }
    }

    fn move_settings_into_place(&self, window: &Window, cx: &mut Context<Self>) {
        self.application.update(cx, |application, cx| {
            application.end_arrival_of_settings_in_time(cx);
        });
        if self.application.read(cx).are_settings_arriving() {
            window.request_animation_frame();
        }
    }

    fn open_menu(&mut self, wanted: WantedMenu, mut place: InWindow<'_, '_, Self>) {
        let mut menu = OpenMenu::new(wanted, &self.application, &mut place);
        menu.when_dismissed(Self::return_from_menu, &mut place);
        self.menu = Some(menu);
        place.cx.notify();
    }

    fn close_menu(&mut self, cx: &mut Context<Self>) {
        if self.menu.take().is_some() {
            cx.notify();
        }
    }

    fn return_from_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = self.menu.take() else {
            return;
        };
        if menu.has_keyboard(window, cx) {
            self.type_in_the_pane(window, cx);
        }
        cx.notify();
    }

    fn type_in_the_pane(&self, window: &mut Window, cx: &mut Context<Self>) {
        let host = self.split_view.read(cx).host().clone();
        host.update(cx, |host, cx| host.focus_shown_pane(window, cx));
    }

    fn show_worktree_list(&mut self, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        self.close_menu(cx);
        window.close_all_dialogs(cx);
        if let Some(view) = &self.worktree_list_dialog {
            WorktreeListDialog::show(view, window, cx);
        }
    }

    fn show_question(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_menu(cx);
        window.close_all_dialogs(cx);
        show_question(&self.application, window, cx);
    }

    fn let_times_in_dialogs_pass(&self, window: &mut Window, cx: &Context<Self>) {
        if self.application.read(cx).question().is_some() {
            window.refresh();
        }
    }

    fn use_system_look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let look = SystemLook::of(window);
        self.application
            .update(cx, |application, cx| application.use_system_look(look, cx));
    }

    fn apply_appearance(&self, window: &mut Window, cx: &mut Context<Self>) {
        let appearance = self.application.read(cx).appearance().clone();
        appearance.apply(window, cx);
    }

    fn note_size(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let zoom = self.application.read(cx).app_zoom();
        let narrow_width = zoom.enlarge(px(NARROW_WINDOW_WIDTH));
        let is_narrow = window.viewport_size().width < narrow_width;
        let placement = placement_of(window);
        self.application.update(cx, |application, cx| {
            application.note_window_width(is_narrow, cx);
            application.note_window_placement(placement, cx);
        });
    }

    fn report_visible_panes(&mut self, window: &Window, cx: &mut Context<Self>) {
        let application = self.application.read(cx);
        let visible = VisiblePanes {
            panes: application.workspace().visible_panes(),
            is_app_in_front: window.is_window_active(),
        };
        if self.reported_panes == visible {
            return;
        }
        self.reported_panes = visible.clone();
        self.application.update(cx, |application, _| {
            application.report_visible_panes(visible);
        });
    }

    fn press_enter_again(&self, event: &KeyDownEvent, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        if is_new_press_of_an_ignored_enter(event, cx) {
            cx.propagate();
            self.press_shortcut(&event.keystroke, InWindow { window, cx });
        }
        finish_pressing_enter(cx);
    }

    fn press_shortcut(&self, keystroke: &Keystroke, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        if is_ignored_enter(keystroke, cx) {
            window.prevent_default();
            cx.stop_propagation();
            return;
        }
        if let Some(panel) = self.panel_that_records_keys(cx) {
            panel.update(cx, |panel, cx| panel.record_keys(keystroke, cx));
            cx.stop_propagation();
            return;
        }
        let application = self.application.read(cx);
        let can_navigate_worktrees = application.worktree_list().is_some();
        if can_navigate_worktrees && self.press_worktree_key(keystroke, InWindow { window, cx }) {
            window.prevent_default();
            cx.stop_propagation();
            return;
        }
        let application = self.application.read(cx);
        let palette_is_open = matches!(
            application.open_list(),
            Some(OpenList::Agents | OpenList::CommandPalette)
        );
        let list_takes_keys = palette_is_open && !application.is_waiting_for_an_answer();
        if list_takes_keys && self.press_palette_key(keystroke, InWindow { window, cx }) {
            window.prevent_default();
            cx.stop_propagation();
            return;
        }
        match self.command_for(keystroke, cx) {
            Some(PressedCommand::LeaveThePane) if !palette_is_open => {
                self.tab_bar
                    .update(cx, |tab_bar, cx| tab_bar.focus_shown_tab(window, cx));
                cx.stop_propagation();
            }
            Some(PressedCommand::Shortcut(action))
                if !belongs_to_text_field(action, window, cx)
                    && !is_pane_input_behind_overview(action, palette_is_open) =>
            {
                self.application
                    .update(cx, |application, cx| run_shortcut(application, action, cx));
                cx.stop_propagation();
            }
            Some(PressedCommand::ControlPaste) if !palette_is_open => {
                self.try_control_paste(InWindow { window, cx });
            }
            _ => {}
        }
    }

    fn press_worktree_key(&self, keys: &Keystroke, place: InWindow<'_, '_, Self>) -> bool {
        let InWindow { window, cx } = place;
        let Some(dialog) = &self.worktree_list_dialog else {
            return false;
        };
        dialog.update(cx, |dialog, cx| {
            dialog.press_navigation_key(keys, InWindow { window, cx })
        })
    }

    fn press_palette_key(&self, keys: &Keystroke, place: InWindow<'_, '_, Self>) -> bool {
        let InWindow { window, cx } = place;
        match self.application.read(cx).open_list() {
            Some(OpenList::Agents) => self.press_overview_key(keys, InWindow { window, cx }),
            Some(OpenList::CommandPalette) => {
                self.press_command_palette_key(keys, InWindow { window, cx })
            }
            _ => false,
        }
    }

    fn press_overview_key(&self, keys: &Keystroke, place: InWindow<'_, '_, Self>) -> bool {
        let InWindow { window, cx } = place;
        self.lists.agents.update(cx, |agents, cx| {
            agents.press_key(keys, InWindow { window, cx })
        })
    }

    fn press_command_palette_key(&self, keys: &Keystroke, place: InWindow<'_, '_, Self>) -> bool {
        let InWindow { window, cx } = place;
        self.lists.command_palette.update(cx, |palette, cx| {
            palette.press_key(keys, InWindow { window, cx })
        })
    }

    fn try_control_paste(&self, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        let host = self.split_view.read(cx).host().clone();
        let pasted = host.update(cx, |host, cx| host.paste_in_focused_pane(window, cx));
        if pasted {
            cx.stop_propagation();
        }
    }

    fn panel_that_records_keys(&self, cx: &App) -> Option<Entity<SettingsPanel>> {
        self.settings_panel
            .clone()
            .filter(|panel| panel.read(cx).is_recording_keys(cx))
    }

    fn command_for(&self, keystroke: &Keystroke, cx: &App) -> Option<PressedCommand> {
        let application = self.application.read(cx);
        let platform = application.platform();
        if application.is_waiting_for_an_answer() {
            return None;
        }
        let pressed = recorded_keys(keystroke, platform);
        if pressed.is_some_and(|pressed| leaves_the_pane(pressed.keys, platform)) {
            return Some(PressedCommand::LeaveThePane);
        }
        let shortcuts = application.shortcuts();
        let action = pressed_action(keystroke, shortcuts, platform)
            .filter(|action| !self.is_match_step_without_find_bar(*action, cx));
        if let Some(action) = action {
            return Some(PressedCommand::Shortcut(action));
        }
        tries_control_paste(keystroke, shortcuts).then_some(PressedCommand::ControlPaste)
    }

    fn is_match_step_without_find_bar(&self, action: ShortcutAction, cx: &App) -> bool {
        let is_match_step = matches!(
            action,
            ShortcutAction::FindNext | ShortcutAction::FindPrevious
        );
        let host = self.split_view.read(cx).host().read(cx);
        is_match_step && !host.is_finding_in_focused_pane(cx)
    }

    fn drag_tab_bar_edge(&self, event: &DragMoveEvent<DraggedTabBarEdge>, cx: &mut Context<Self>) {
        let width = event.event.position.x - event.bounds.left();
        self.tab_bar
            .update(cx, |tab_bar, cx| tab_bar.move_edge_to(width, cx));
    }
}

fn listen_to_keys(window: &Window, cx: &mut Context<MainWindow>) -> Subscription {
    let this_window = window.window_handle();
    let main_window = cx.weak_entity();
    cx.intercept_keystrokes(move |event, window, cx| {
        let is_in_this_window = window.window_handle() == this_window;
        let Some(main_window) = main_window.upgrade().filter(|_| is_in_this_window) else {
            return;
        };
        main_window.update(cx, |main_window, cx| {
            main_window.press_shortcut(&event.keystroke, InWindow { window, cx });
        });
    })
}

fn is_pane_input_behind_overview(action: ShortcutAction, overview_is_open: bool) -> bool {
    let uses_pane_input = matches!(
        action,
        ShortcutAction::Copy
            | ShortcutAction::Paste
            | ShortcutAction::Find
            | ShortcutAction::FindNext
            | ShortcutAction::FindPrevious
    );
    overview_is_open && uses_pane_input
}

fn belongs_to_text_field(action: ShortcutAction, window: &mut Window, cx: &mut App) -> bool {
    let is_text_action = matches!(action, ShortcutAction::Copy | ShortcutAction::Paste);
    is_text_action && window.has_focused_input(cx)
}

fn spoken_text(spoken: &SpokenText) -> LiveRegion {
    LiveRegion::new(("spoken-text", spoken.number), spoken.text.clone())
        .absolute()
        .size_0()
        .overflow_hidden()
}

impl Render for MainWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.move_settings_into_place(window, cx);
        let colours = *self.application.read(cx).appearance().colours();
        let is_app_in_front = window.is_window_active();
        let platform = self.application.read(cx).platform();
        let menu = self.menu.as_ref().map(OpenMenu::drawn);
        let open_list = self.application.read(cx).open_list();
        let open_list = open_list.map(|list| self.lists.drawn(list));
        div()
            .id("main-window")
            .hears_released_enter()
            .capture_key_down(cx.listener(|main_window, event, window, cx| {
                main_window.press_enter_again(event, InWindow { window, cx });
            }))
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .text_size(sized(TEXT_SIZE))
            .line_height(relative(LINE_HEIGHT))
            .text_color(colours.ink)
            .child(title_bar(&self.application, is_app_in_front, cx))
            .child(
                div()
                    .id("window-content")
                    .relative()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .on_drag_move(cx.listener(|main_window, event, _, cx| {
                        main_window.drag_tab_bar_edge(event, cx);
                    }))
                    .child(self.tab_bar.clone())
                    .child(self.split_view.clone())
                    .children(self.settings_panel.clone()),
            )
            .child(self.alert_centre.clone())
            .children(open_list)
            .child(spoken_text(self.application.read(cx).spoken()))
            .children(feedback_pill(&self.application, &self.reopen_focus, cx))
            .children(menu)
            .child(whole_notches_for_lists(platform))
    }
}
