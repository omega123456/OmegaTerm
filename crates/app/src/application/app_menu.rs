use gpui::{Action, App, Context, KeyBinding, Menu, MenuItem, WeakEntity, actions};
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::actions::run_shortcut;

use super::state::Application;

const NAME: &str = "omegaTerm";

actions!(
    omegaterm,
    [
        Quit,
        HideApp,
        HideOtherApps,
        ShowAllApps,
        MinimiseWindow,
        ZoomWindow
    ]
);

#[derive(Action, Clone, Debug, PartialEq)]
#[action(namespace = omegaterm, no_json)]
struct RunShortcut(ShortcutAction);

pub fn install(application: WeakEntity<Application>, cx: &mut App) {
    if Platform::current() != Platform::Mac {
        return;
    }
    bind_system_keys(cx);
    listen_to_app_commands(cx);
    listen_to_window_commands(cx);
    listen_to_shortcuts(application, cx);
    cx.set_menus(menus());
}

fn bind_system_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-h", HideApp, None),
        KeyBinding::new("alt-cmd-h", HideOtherApps, None),
        KeyBinding::new("cmd-m", MinimiseWindow, None),
    ]);
}

fn listen_to_app_commands(cx: &mut App) {
    cx.on_action(|_: &HideApp, cx| cx.hide());
    cx.on_action(|_: &HideOtherApps, cx| cx.hide_other_apps());
    cx.on_action(|_: &ShowAllApps, cx| cx.unhide_other_apps());
}

fn listen_to_window_commands(cx: &mut App) {
    cx.on_action(|_: &MinimiseWindow, cx| with_window(cx, |window| window.minimize_window()));
    cx.on_action(|_: &ZoomWindow, cx| with_window(cx, |window| window.zoom_window()));
}

fn with_window(cx: &mut App, change: impl FnOnce(&gpui::Window)) {
    let Some(window) = cx.active_window() else {
        return;
    };
    let _ = window.update(cx, |_, window, _| change(window));
}

fn listen_to_shortcuts(application: WeakEntity<Application>, cx: &mut App) {
    let quitting = application.clone();
    cx.on_action(move |_: &Quit, cx| {
        let _ = quitting.update(cx, Application::quit_when_agreed);
    });
    cx.on_action(move |wanted: &RunShortcut, cx| {
        let _ = application.update(cx, |application, cx| {
            run_unless_asking(application, wanted.0, cx);
        });
    });
}

fn run_unless_asking(
    application: &mut Application,
    action: ShortcutAction,
    cx: &mut Context<Application>,
) {
    if !application.is_waiting_for_an_answer() {
        run_shortcut(application, action, cx);
    }
}

pub fn menus() -> Vec<Menu> {
    vec![
        Menu::new(NAME).items([
            shortcut(ShortcutAction::Settings),
            MenuItem::separator(),
            MenuItem::action("Hide omegaTerm", HideApp),
            MenuItem::action("Hide Others", HideOtherApps),
            MenuItem::action("Show All", ShowAllApps),
            MenuItem::separator(),
            MenuItem::action("Quit omegaTerm", Quit),
        ]),
        Menu::new("Shell").items([
            shortcut(ShortcutAction::NewTerminal),
            MenuItem::separator(),
            shortcut(ShortcutAction::SplitRight),
            shortcut(ShortcutAction::SplitDown),
            MenuItem::separator(),
            shortcut(ShortcutAction::ClosePane),
            shortcut(ShortcutAction::CloseTab),
            shortcut(ShortcutAction::ReopenClosed),
        ]),
        Menu::new("Edit").items([
            shortcut(ShortcutAction::Copy),
            shortcut(ShortcutAction::Paste),
            MenuItem::separator(),
            shortcut(ShortcutAction::Find),
        ]),
        Menu::new("View").items([
            shortcut(ShortcutAction::CommandPalette),
            MenuItem::separator(),
            shortcut(ShortcutAction::Sidebar),
            shortcut(ShortcutAction::Zoom),
            MenuItem::separator(),
            shortcut(ShortcutAction::BiggerText),
            shortcut(ShortcutAction::SmallerText),
        ]),
        Menu::new("Window").items([
            MenuItem::action("Minimize", MinimiseWindow),
            MenuItem::action("Zoom", ZoomWindow),
            MenuItem::separator(),
            shortcut(ShortcutAction::PreviousTab),
            shortcut(ShortcutAction::NextTab),
            MenuItem::separator(),
            shortcut(ShortcutAction::ShowLayouts),
            shortcut(ShortcutAction::SaveLayout),
            MenuItem::separator(),
            shortcut(ShortcutAction::ShowSnapshots),
            shortcut(ShortcutAction::TakeSnapshot),
        ]),
    ]
}

fn shortcut(action: ShortcutAction) -> MenuItem {
    MenuItem::action(action.label(), RunShortcut(action))
}
