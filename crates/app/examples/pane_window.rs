mod live_panes;

use std::path::PathBuf;

use anyhow::Context as _;
use gpui::{
    App, AppContext as _, Bounds, Context, Entity, Focusable as _, InteractiveElement as _,
    IntoElement, KeyBinding, ParentElement as _, PromptLevel, Render, Styled as _, Subscription,
    TitlebarOptions, Window, WindowBounds, WindowOptions, actions, div, px, size,
};
use gpui_component::Root;
use live_panes::{LivePanes, LivePanesSetup};
use omegaterm_app::application;
use omegaterm_app::bundled_assets::BundledAssets;
use omegaterm_app::terminal_pane::first_start_tips::FirstStartFacts;
use omegaterm_app::terminal_pane::messages::PaneMessage;
use omegaterm_app::terminal_pane::pane::TerminalPane;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::input::PasteStyle;
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::shells::{Platform, ShellId};
use omegaterm_engine::folders::PersonalFolders;

const WINDOW_TITLE: &str = "omegaTerm: one pane";
const SHELL_OPTION: &str = "--shell";
const THROWAWAY_OPTION: &str = "--throwaway-home";
const TIPS_OPTION: &str = "--tips";
const PASTE_ANSWERS: [&str; 3] = ["Paste", "Paste as one line", "Cancel"];

actions!(pane_window, [Copy, Paste, Find]);

struct PaneWindow {
    pane: Entity<TerminalPane>,
    _live_panes: Entity<LivePanes>,
    _subscriptions: [Subscription; 2],
}

fn main() -> anyhow::Result<()> {
    let throwaway_home = tempfile::tempdir()?;
    let personal = personal_folders(throwaway_home.path().into())?;
    let shell = chosen_shell()?;
    gpui_platform::application()
        .with_assets(BundledAssets)
        .run(move |cx| {
            application::prepare(cx);
            bind_keys(cx);
            cx.on_window_closed(|cx, _window| cx.quit()).detach();
            if let Err(problem) = open_window(personal, shell, cx) {
                eprintln!("The window did not open: {problem:#}");
                cx.quit();
            }
            cx.activate(true);
        });
    Ok(())
}

fn personal_folders(throwaway_home: PathBuf) -> anyhow::Result<PersonalFolders> {
    if has_option(THROWAWAY_OPTION) {
        return Ok(PersonalFolders::in_home(&throwaway_home));
    }
    PersonalFolders::of_current_person().context("there is no home folder")
}

fn has_option(name: &str) -> bool {
    std::env::args().any(|argument| argument == name)
}

fn chosen_shell() -> anyhow::Result<ShellId> {
    let name = std::env::args()
        .skip_while(|argument| argument != SHELL_OPTION)
        .nth(1);
    let usual_shell = ShellId::system_default(Platform::current());
    Ok(name.map_or(Ok(usual_shell), ShellId::try_from)?)
}

fn bind_keys(cx: &mut App) {
    let (copy, paste, find) = match Platform::current() {
        Platform::Mac => ("cmd-c", "cmd-v", "cmd-f"),
        Platform::Windows => ("ctrl-shift-c", "ctrl-shift-v", "ctrl-shift-f"),
    };
    cx.bind_keys([
        KeyBinding::new(copy, Copy, None),
        KeyBinding::new(paste, Paste, None),
        KeyBinding::new(find, Find, None),
    ]);
}

fn open_window(personal: PersonalFolders, shell: ShellId, cx: &mut App) -> anyhow::Result<()> {
    let bounds = Bounds::centered(None, size(px(900.0), px(560.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some(WINDOW_TITLE.into()),
            ..TitlebarOptions::default()
        }),
        ..WindowOptions::default()
    };
    let folder = personal
        .root()
        .parent()
        .map(PathBuf::from)
        .unwrap_or_default();
    let setup = LivePanesSetup {
        personal,
        settings: Settings::default(),
        shell,
        folder,
    };
    let live_panes = LivePanes::open(setup, cx)?;
    cx.open_window(options, |window, cx| {
        let content = cx.new(|cx| PaneWindow::new(live_panes, window, cx));
        cx.new(|cx| Root::new(content, window, cx))
    })
    .detach_and_log_err(cx);
    Ok(())
}

impl PaneWindow {
    fn new(live_panes: Entity<LivePanes>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        live_panes.update(cx, |live_panes, cx| live_panes.add_pane(window, cx));
        let pane = live_panes.read(cx).panes[0].view.clone();
        pane.read(cx).focus_handle(cx).focus(window, cx);
        if has_option(TIPS_OPTION) {
            pane.update(cx, |pane, cx| pane.show_tips(&example_facts(), cx));
        }
        let subscriptions = [
            cx.subscribe(&live_panes, |_, _, event, cx| close_with_shell(event, cx)),
            cx.subscribe_in(&pane, window, |_, pane, message, window, cx| {
                answer(pane, message, window, cx);
            }),
        ];
        Self {
            pane,
            _live_panes: live_panes,
            _subscriptions: subscriptions,
        }
    }
}

fn example_facts() -> FirstStartFacts {
    FirstStartFacts {
        shell_name: ShellId::system_default(Platform::current()).label(),
        has_copied_history: true,
        new_tab_keys: "Cmd+T".into(),
        split_right_keys: "Cmd+D".into(),
    }
}

fn close_with_shell(event: &Event, cx: &App) {
    match event {
        Event::Pane {
            event: PaneEvent::Closed,
            ..
        } => cx.quit(),
        Event::ProblemFound(problem) => eprintln!("{problem:?}"),
        _ => {}
    }
}

fn answer(
    pane: &Entity<TerminalPane>,
    message: &PaneMessage,
    window: &mut Window,
    cx: &mut Context<PaneWindow>,
) {
    match message {
        PaneMessage::AsksToPaste { text } => ask_before_pasting(pane.clone(), text, window, cx),
        PaneMessage::AsksForMenu { position } => {
            window.set_window_title(&format!("The pane asks for its menu at {position:?}"));
        }
        PaneMessage::ColourRoleChosen(_) => {}
    }
}

fn ask_before_pasting(
    pane: Entity<TerminalPane>,
    text: &str,
    window: &mut Window,
    cx: &mut Context<PaneWindow>,
) {
    let line_count = text.lines().count();
    let question = format!("Paste {line_count} lines into the running program?");
    let first_line = text.lines().next();
    let answer = window.prompt(
        PromptLevel::Warning,
        &question,
        first_line,
        &PASTE_ANSWERS,
        cx,
    );
    let text = text.to_owned();
    cx.spawn(async move |_, cx| {
        let style = match answer.await {
            Ok(0) => PasteStyle::KeepLines,
            Ok(1) => PasteStyle::OneLine,
            _ => return,
        };
        pane.update(cx, |pane, _cx| pane.paste(text, style));
    })
    .detach();
}

impl Render for PaneWindow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .on_action(cx.listener(|view, _: &Copy, _window, cx| view.pane.read(cx).copy()))
            .on_action(cx.listener(|view, _: &Paste, _window, cx| {
                view.pane
                    .update(cx, |pane, cx| pane.paste_from_clipboard(cx));
            }))
            .on_action(cx.listener(|view, _: &Find, window, cx| {
                view.pane.update(cx, |pane, cx| pane.find(window, cx));
            }))
            .child(self.pane.clone())
    }
}
