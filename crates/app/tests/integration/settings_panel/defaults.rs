use gpui::{TestAppContext, px, size};
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::{Colour, ColourChanges};
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::layout::{ColourOwner, OwnColours};
use omegaterm_engine::contract::prompt::{
    FolderStyle, PromptLines, PromptOrder, PromptPart, PromptPartShown, PromptSettings,
    PromptSymbol,
};
use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::settings::{
    AlertSettings, AlertSound, CursorShape, GeneralSettings, LookSettings, MouseSettings,
    NewAgents, RightClick, SettingChange, Settings, SettingsRequest, TabRows, TerminalSettings,
    ThemeName, UpdateChecks,
};
use omegaterm_engine::contract::shells::{Platform, ShellId};
use omegaterm_engine::contract::worktrees::WorktreeFolder;

use crate::support::sample_application::SampleSetup;

use super::panel_tester::PanelTester;

const NEW_COLOUR: Colour = Colour::from_hex(0xf87171);

const HALF_OF_THE_LOOK_PAGE: usize = 6;

struct Reset {
    page: SettingsPage,
    label: &'static str,
    change: SettingChange,
    control_after: &'static str,
}

fn look_reset(label: &'static str, change: SettingChange) -> Reset {
    reset(SettingsPage::Look, label, change)
}

fn reset(page: SettingsPage, label: &'static str, change: SettingChange) -> Reset {
    Reset {
        page,
        label,
        change,
        control_after: "",
    }
}

impl Reset {
    fn going_on_to(self, control: &'static str) -> Self {
        Self {
            control_after: control,
            ..self
        }
    }
}

fn everything_changed() -> Settings {
    Settings {
        look: LookSettings {
            theme: ThemeName::Nord,
            follow_system: true,
            font_family: "Menlo".into(),
            font_size: 14.5,
            line_height: 1.2,
            ligatures: false,
            blur: false,
            cursor: CursorShape::Block,
            opacity: 80,
            pane_padding: 4,
            tab_rows: TabRows::OneLine,
            app_zoom: 90,
        },
        general: GeneralSettings {
            shell_mac: ShellId::Fish,
            shell_windows: ShellId::Cmd,
            shell_prompt: true,
            ssh_command_line: false,
            sudo_command_line: false,
            worktree_folder: WorktreeFolder::try_from("~/copies".to_owned()).unwrap(),
            ask_before_stopping: false,
            update_checks: UpdateChecks::Off,
            resume_agents: false,
            new_agents: NewAgents::NewTab,
        },
        terminal: TerminalSettings {
            scrollback_lines: 5000,
            full_screen_function_keys: false,
            ..TerminalSettings::default()
        },
        mouse: MouseSettings {
            copy_on_select: false,
            right_click: RightClick::Menu,
            ctrl_c_copies: false,
            warn_before_pasting: false,
        },
        alerts: AlertSettings {
            commands: false,
            commands_from_seconds: 60,
            sound: AlertSound::All,
        },
        ..Settings::default()
    }
}

fn look_resets() -> [Reset; 12] {
    [
        look_reset("Reset zoom to 100%", SettingChange::AppZoom(100)).going_on_to("Zoom"),
        look_reset(
            "Reset theme to Tokyo Night",
            SettingChange::Theme(ThemeName::TokyoNight),
        )
        .going_on_to("Tokyo Night theme"),
        look_reset(
            "Reset following the system to off",
            SettingChange::FollowSystem(false),
        )
        .going_on_to("Light by day, dark by night, with the system"),
        look_reset(
            "Reset font to JetBrains Mono",
            SettingChange::FontFamily("JetBrains Mono".into()),
        )
        .going_on_to("Font"),
        look_reset("Reset ligatures to on", SettingChange::Ligatures(true))
            .going_on_to("Join symbols such as => and != (ligatures)"),
        look_reset("Reset font size to 13", SettingChange::FontSize(13.0)).going_on_to("Font size"),
        look_reset("Reset line height to 1.5", SettingChange::LineHeight(1.5))
            .going_on_to("Line height"),
        look_reset(
            "Reset space around text to 12",
            SettingChange::PanePadding(12),
        )
        .going_on_to("Space around text"),
        look_reset(
            "Reset background opacity to 100%",
            SettingChange::Opacity(100),
        )
        .going_on_to("Background opacity"),
        look_reset("Reset blur to on", SettingChange::Blur(true))
            .going_on_to("Blur what's behind the window"),
        look_reset(
            "Reset cursor to Bar",
            SettingChange::Cursor(CursorShape::Bar),
        )
        .going_on_to("Bar"),
        look_reset(
            "Reset tab rows to Two lines",
            SettingChange::TabRows(TabRows::TwoLines),
        )
        .going_on_to("Two lines"),
    ]
}

fn general_resets() -> [Reset; 8] {
    let page = SettingsPage::General;
    [
        reset(
            page,
            "Reset shell to zsh",
            SettingChange::DefaultShell(ShellId::Zsh),
        )
        .going_on_to("Opens in new tabs and splits"),
        reset(
            page,
            "Reset the command line over SSH to on",
            SettingChange::SshCommandLine(true),
        )
        .going_on_to("Use the command line over SSH"),
        reset(
            page,
            "Reset the command line after sudo and su to on",
            SettingChange::SudoCommandLine(true),
        )
        .going_on_to("Use the command line after sudo and su"),
        reset(
            page,
            "Reset resuming agents to on",
            SettingChange::ResumeAgents(true),
        )
        .going_on_to("Resume agents after a restart"),
        reset(
            page,
            "Reset opening background agents to Ask where to open them",
            SettingChange::NewAgents(NewAgents::Ask),
        )
        .going_on_to("When an agent starts others in the background"),
        reset(
            page,
            "Reset saved lines to 10,000",
            SettingChange::ScrollbackLines(10_000),
        )
        .going_on_to("Lines each pane keeps"),
        reset(
            page,
            "Reset asking before stopping to on",
            SettingChange::AskBeforeStopping(true),
        )
        .going_on_to("Ask before stopping a running command"),
        reset(
            page,
            "Reset checking for updates to Every day",
            SettingChange::UpdateChecks(UpdateChecks::Daily),
        )
        .going_on_to("Check for updates"),
    ]
}

fn prompt_resets() -> [Reset; 7] {
    let page = SettingsPage::Prompt;
    let hidden_username = PromptPartShown {
        part: PromptPart::Username,
        is_shown: true,
    };
    [
        reset(
            page,
            "Reset the order of the parts to the usual one",
            SettingChange::PromptParts(PromptOrder::default()),
        )
        .going_on_to("Move Clock"),
        reset(
            page,
            "Reset Username to on",
            SettingChange::PromptPartShown(hidden_username),
        )
        .going_on_to("Colour of Username"),
        reset(
            page,
            "Reset the layout to Two lines",
            SettingChange::PromptLines(PromptLines::Two),
        )
        .going_on_to("Two lines"),
        reset(
            page,
            "Reset the empty line to off",
            SettingChange::PromptEmptyLine(false),
        )
        .going_on_to("Empty line between commands"),
        reset(
            page,
            "Reset the symbol to ❯",
            SettingChange::PromptSymbol(PromptSymbol::default()),
        )
        .going_on_to("Symbol where you type"),
        reset(
            page,
            "Reset the folder to Shorten when there's no room",
            SettingChange::PromptFolder(FolderStyle::WhenNeeded),
        )
        .going_on_to("Folder"),
        reset(
            page,
            "Reset the time limit to 3 seconds",
            SettingChange::PromptTimeFrom(3),
        )
        .going_on_to("Times from, in seconds"),
    ]
}

fn changed_prompt() -> Settings {
    Settings {
        prompt: PromptSettings {
            parts: PromptOrder::default().with_part_at(PromptPart::Clock, 0),
            hidden: [PromptPart::Username, PromptPart::Clock].into(),
            lines: PromptLines::One,
            symbol: PromptSymbol::try_from("$".to_owned()).unwrap(),
            empty_line: true,
            folder: FolderStyle::Name,
            time_from_seconds: 10,
            ..PromptSettings::default()
        },
        ..Settings::default()
    }
}

fn mouse_and_alert_resets() -> [Reset; 7] {
    let page = SettingsPage::Mouse;
    [
        reset(
            page,
            "Reset copying selected text to on",
            SettingChange::CopyOnSelect(true),
        )
        .going_on_to("Copies it straight away"),
        reset(
            page,
            "Reset right-click to Pastes",
            SettingChange::RightClick(RightClick::Paste),
        )
        .going_on_to("Pastes"),
        reset(
            page,
            "Reset warning before pasting to on",
            SettingChange::WarnBeforePasting(true),
        )
        .going_on_to("Warn before pasting several lines"),
        reset(
            page,
            "Reset copying with Ctrl+C to on",
            SettingChange::CtrlCCopies(true),
        )
        .going_on_to("Copies if text is selected, otherwise stops the command"),
        reset(
            SettingsPage::Alerts,
            "Reset command alerts to on",
            SettingChange::CommandAlerts(true),
        )
        .going_on_to("Alert when a long command finishes"),
        reset(
            SettingsPage::Alerts,
            "Reset the time limit for command alerts to 30 seconds",
            SettingChange::CommandAlertsFrom(30),
        )
        .going_on_to("Alert from, in seconds"),
        reset(
            SettingsPage::Alerts,
            "Reset sound to Off",
            SettingChange::Sound(AlertSound::Off),
        )
        .going_on_to("Off"),
    ]
}

fn assert_goes_back_with_the_keyboard(
    resets: impl IntoIterator<Item = Reset>,
    cx: &mut TestAppContext,
) {
    let mut window = PanelTester::open(SettingsPage::Look, cx);
    window.use_settings(everything_changed());
    assert_each_goes_back(resets, &mut window);
}

fn assert_each_goes_back(resets: impl IntoIterator<Item = Reset>, window: &mut PanelTester<'_>) {
    for reset in resets {
        window.change(|application, cx| application.open_settings(reset.page, cx));
        window.use_control(reset.label, "enter");
        window.assert_changed_in_one_step(&[reset.change]);
        assert!(
            window.has_keyboard_on(reset.control_after),
            "after {}",
            reset.label
        );
    }
}

#[gpui::test]
fn the_first_changed_settings_of_the_look_page_name_and_use_their_defaults(
    cx: &mut TestAppContext,
) {
    let first_resets = look_resets().into_iter().take(HALF_OF_THE_LOOK_PAGE);
    assert_goes_back_with_the_keyboard(first_resets, cx);
}

#[gpui::test]
fn the_other_changed_settings_of_the_look_page_name_and_use_their_defaults(
    cx: &mut TestAppContext,
) {
    let other_resets = look_resets().into_iter().skip(HALF_OF_THE_LOOK_PAGE);
    assert_goes_back_with_the_keyboard(other_resets, cx);
}

#[gpui::test]
fn every_changed_setting_of_the_prompt_page_names_and_uses_its_default(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Prompt, cx);
    window.use_settings(changed_prompt());
    assert_each_goes_back(prompt_resets(), &mut window);
}

#[gpui::test]
fn the_shells_own_prompt_goes_back_to_off(cx: &mut TestAppContext) {
    let reset = reset(
        SettingsPage::Prompt,
        "Reset the shell's own prompt to off",
        SettingChange::ShellPrompt(false),
    );
    let reset = reset.going_on_to("Show my shell's own prompt");
    assert_goes_back_with_the_keyboard([reset], cx);
}

#[gpui::test]
fn every_changed_setting_of_the_general_page_names_and_uses_its_default(cx: &mut TestAppContext) {
    assert_goes_back_with_the_keyboard(general_resets(), cx);
}

#[gpui::test]
fn every_changed_setting_of_the_other_pages_names_and_uses_its_default(cx: &mut TestAppContext) {
    assert_goes_back_with_the_keyboard(mouse_and_alert_resets(), cx);
}

#[gpui::test]
fn the_function_keys_of_full_screen_programs_go_back_to_on(cx: &mut TestAppContext) {
    let reset = reset(
        SettingsPage::Keys,
        "Reset function keys for full-screen programs to on",
        SettingChange::FullScreenFunctionKeys(true),
    );
    let reset = reset.going_on_to("Full-screen programs get function keys");
    assert_goes_back_with_the_keyboard([reset], cx);
}

#[gpui::test]
fn settings_at_their_default_have_no_reset_button(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Look, cx);

    for page in SettingsPage::ALL {
        window.change(|application, cx| application.open_settings(*page, cx));
        let elements = window.accessible_elements();
        let reset = elements
            .iter()
            .find(|element| element.label().starts_with("Reset"));
        assert!(reset.is_none(), "{page:?}");
    }
}

#[gpui::test]
fn no_row_jumps_when_reset_buttons_appear(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Look, cx);
    window.cx.simulate_resize(size(px(1400.0), px(2400.0)));
    let last_control = "Tab rows: One line";
    let place_before = window.place_of(last_control);

    let mut changed = everything_changed();
    changed.look.app_zoom = 100;
    changed.look.opacity = 100;
    changed.colors = ColourChanges::from([(ColourRole::FishColorCommand, NEW_COLOUR)]);
    window.use_settings(changed);

    assert!(window.is_on_screen("reset-cursor"));
    assert_eq!(window.place_of(last_control), place_before);
}

#[gpui::test]
fn a_slider_moved_with_the_keys_follows_its_reset(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Look, cx);
    window.use_control("Font size", "right right right");
    window.assert_changed(&SettingChange::FontSize(14.5));

    let mut changed = Settings::default();
    changed.look.font_size = 14.5;
    window.use_settings(changed);
    window.use_settings(Settings::default());

    let slider = window.accessible("Slider", "Font size").unwrap();
    assert_eq!(slider.state("numeric_value").as_f64(), Some(13.0));
}

#[gpui::test]
fn windows_goes_back_to_its_own_shell(cx: &mut TestAppContext) {
    let setup = SampleSetup {
        platform: Platform::Windows,
        settings: everything_changed(),
        ..SampleSetup::default()
    };
    let mut window = PanelTester::open_with(setup, SettingsPage::General, cx);

    window.use_control("Reset shell to PowerShell", "enter");

    window.assert_changed_in_one_step(&[SettingChange::DefaultShell(ShellId::PowerShell)]);
}

#[gpui::test]
fn a_colour_names_the_colour_it_goes_back_to(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Look, cx);
    let row = format!("tab-{}", window.shown_tab().id);
    window.right_click(&row);
    window.choose_in_menu("Move to a new group");
    window.press("escape");
    let command = ColourRole::FishColorCommand;
    let has_reset = |window: &mut PanelTester<'_>, target: &str| {
        let label = format!("Reset Command to {target}");
        window.accessible("Button", &label).is_some()
    };
    let tab = window.shown_tab();
    let recolour = |window: &mut PanelTester<'_>, owner: ColourOwner, hex: u32| {
        let colours = ColourChanges::from([(command, Colour::from_hex(hex))]);
        window.receive(Event::OwnColoursRestored(OwnColours { owner, colours }));
    };

    window.use_settings(Settings {
        colors: ColourChanges::from([(command, NEW_COLOUR)]),
        ..Settings::default()
    });
    assert!(has_reset(&mut window, "the theme's colour, #7dcfff"));

    recolour(&mut window, ColourOwner::Tab(tab.id), 0x0000ff);
    window.click("Where the colour changes: This tab");
    assert!(has_reset(&mut window, "the colour for everywhere, #f87171"));

    recolour(
        &mut window,
        ColourOwner::Group(tab.group.unwrap()),
        0x00ff00,
    );
    assert!(has_reset(&mut window, "this group's colour, #00ff00"));
}

#[gpui::test]
fn a_reset_colour_of_a_tab_is_one_step(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Look, cx);
    let owner = ColourOwner::Tab(window.shown_tab().id);
    window.click("Where the colour changes: This tab");
    window.click("choose-fish_color_command");
    window.click("swatch-#f87171");
    window.press("escape");
    let before = window.workspace().own_colours(owner).unwrap();

    window.click("reset-fish_color_command");

    assert!(window.has_requested(&SettingsRequest::RememberOwnColoursInOneStep(before)));
    let after = window.workspace().own_colours(owner).unwrap();
    assert!(after.colours.is_empty());
}
