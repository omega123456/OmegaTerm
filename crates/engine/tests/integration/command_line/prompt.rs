use std::path::{Path, PathBuf};
use std::time::Duration;

use jiff::civil::time;
use omegaterm_engine::command_line::prompt::{
    PromptFacts, PromptLook, PromptUser, PromptWord, WrittenPrompt, short_folder_elsewhere,
};
use omegaterm_engine::contract::activity::ExitStatus;
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::prompt::{
    FolderStyle, PromptColour, PromptLines, PromptOrder, PromptPart, PromptSettings, PromptSymbol,
};
use omegaterm_engine::contract::remote::ServerName;
use omegaterm_engine::git_changes::GitChanges;

const WIDE: usize = 200;
const NARROW: usize = 45;
const DEEP_FOLDER: &str = "/home/me/Projects/omegaTerm/crates/engine/src/command_line/session";

fn facts() -> PromptFacts {
    PromptFacts {
        user: PromptUser::at_home("me".into()),
        folder: PathBuf::from("/home/me/code"),
        home: PathBuf::from("/home/me"),
        is_elsewhere: true,
        ..PromptFacts::default()
    }
}

fn busy_facts() -> PromptFacts {
    PromptFacts {
        branch: Some("main".into()),
        last_status: Some(ExitStatus(127)),
        last_duration: Some(Duration::from_secs(72)),
        appeared: Some(time(9, 5, 0, 0)),
        ..facts()
    }
}

fn as_user(name: &str, facts: PromptFacts) -> PromptFacts {
    PromptFacts {
        user: PromptUser::compared_with("me", name.into()),
        ..facts
    }
}

fn on_server(facts: PromptFacts) -> PromptFacts {
    PromptFacts {
        server: Some(ServerName::new("web1")),
        ..facts
    }
}

fn everything_shown() -> PromptSettings {
    PromptSettings {
        hidden: [].into(),
        ..PromptSettings::default()
    }
}

fn hiding(parts: impl IntoIterator<Item = PromptPart>) -> PromptSettings {
    PromptSettings {
        hidden: parts.into_iter().collect(),
        ..PromptSettings::default()
    }
}

fn plain(prompt: &str) -> String {
    let colours = regex::Regex::new("\x1b\\[[0-9;]*m").unwrap();
    colours.replace_all(prompt, "").into_owned()
}

fn text_at(columns: usize, facts: &PromptFacts, settings: &PromptSettings) -> String {
    plain(&facts.text(&PromptLook { settings, columns }))
}

fn text(facts: &PromptFacts, settings: &PromptSettings) -> String {
    text_at(WIDE, facts, settings)
}

fn usual_text(facts: &PromptFacts) -> String {
    text(facts, &PromptSettings::default())
}

fn written(facts: &PromptFacts, settings: &PromptSettings) -> WrittenPrompt {
    facts.written(&PromptLook {
        settings,
        columns: WIDE,
    })
}

fn role_in(line: &[PromptWord], text: &str) -> ColourRole {
    line.iter().find(|word| word.text == text).unwrap().role
}

#[test]
fn the_usual_prompt_has_every_part_but_the_clock() {
    assert_eq!(
        usual_text(&busy_facts()),
        "me ~/code main exit 127 took 1m 12s\n❯ "
    );
    assert_eq!(usual_text(&facts()), "me ~/code\n❯ ");
}

#[test]
fn the_clock_shows_the_time_when_the_prompt_appeared() {
    let shown = text(&busy_facts(), &everything_shown());
    assert_eq!(shown, "me ~/code main exit 127 took 1m 12s 09:05\n❯ ");
}

#[test]
fn success_and_the_home_folder_are_short() {
    let at_home = PromptFacts {
        folder: "/home/me".into(),
        last_status: Some(ExitStatus::SUCCESS),
        ..facts()
    };
    assert_eq!(usual_text(&at_home), "me ~\n❯ ");
}

#[test]
fn the_parts_follow_the_chosen_order() {
    let settings = PromptSettings {
        parts: PromptOrder::from(vec![
            PromptPart::Clock,
            PromptPart::Exit,
            PromptPart::Time,
            PromptPart::Branch,
            PromptPart::Folder,
            PromptPart::Username,
        ]),
        ..everything_shown()
    };
    assert_eq!(
        text(&busy_facts(), &settings),
        "09:05 exit 127 took 1m 12s main ~/code me\n❯ "
    );
}

#[test]
fn hidden_parts_leave_no_gap_behind() {
    let settings = hiding([PromptPart::Folder, PromptPart::Exit, PromptPart::Clock]);
    assert_eq!(text(&busy_facts(), &settings), "me main took 1m 12s\n❯ ");

    let nothing = hiding(PromptPart::ALL.iter().copied());
    assert_eq!(text(&busy_facts(), &nothing), "❯ ");
}

#[test]
fn one_line_holds_the_parts_and_the_symbol() {
    let settings = PromptSettings {
        lines: PromptLines::One,
        ..PromptSettings::default()
    };
    assert_eq!(text(&facts(), &settings), "me ~/code ❯ ");

    let without_symbol = PromptSettings {
        symbol: PromptSymbol::try_from(String::new()).unwrap(),
        ..settings
    };
    assert_eq!(text(&facts(), &without_symbol), "me ~/code ");
}

#[test]
fn two_lines_without_a_symbol_leave_the_second_line_free() {
    let settings = PromptSettings {
        symbol: PromptSymbol::try_from(String::new()).unwrap(),
        ..PromptSettings::default()
    };
    assert_eq!(text(&facts(), &settings), "me ~/code\n");
}

#[test]
fn the_empty_line_needs_something_above() {
    let settings = PromptSettings {
        empty_line: true,
        ..PromptSettings::default()
    };
    assert_eq!(text(&facts(), &settings), "me ~/code\n❯ ");

    let below_output = PromptFacts {
        has_something_above: true,
        ..facts()
    };
    assert_eq!(text(&below_output, &settings), "\nme ~/code\n❯ ");
    assert_eq!(usual_text(&below_output), "me ~/code\n❯ ");
}

#[test]
fn a_command_time_shows_from_the_chosen_number_of_seconds() {
    let after = |milliseconds| PromptFacts {
        last_duration: Some(Duration::from_millis(milliseconds)),
        ..facts()
    };
    assert_eq!(usual_text(&after(2_999)), "me ~/code\n❯ ");
    assert_eq!(usual_text(&after(3_000)), "me ~/code took 3s\n❯ ");

    let always = PromptSettings {
        time_from_seconds: 0,
        ..PromptSettings::default()
    };
    assert_eq!(text(&after(1), &always), "me ~/code took 0s\n❯ ");
}

#[test]
fn a_folder_has_three_styles() {
    let text_with = |folder: &str, style: FolderStyle| {
        let facts = PromptFacts {
            folder: folder.into(),
            ..facts()
        };
        let settings = PromptSettings {
            folder: style,
            ..hiding([PromptPart::Username, PromptPart::Clock])
        };
        text(&facts, &settings).replace("\n❯ ", "")
    };
    let projects = "/home/me/Projects/.config/omegaTerm";
    assert_eq!(
        text_with(projects, FolderStyle::WhenNeeded),
        "~/Projects/.config/omegaTerm"
    );
    assert_eq!(text_with(projects, FolderStyle::Always), "~/P/.c/omegaTerm");
    assert_eq!(text_with(projects, FolderStyle::Name), "omegaTerm");
    assert_eq!(text_with("/etc/ssh", FolderStyle::Always), "/e/ssh");
    for style in FolderStyle::ALL {
        assert_eq!(text_with("/home/me", *style), "~");
        assert_eq!(text_with("/", *style), "/");
        assert_eq!(text_with("/etc", *style).trim_start_matches('/'), "etc");
    }
}

#[test]
fn a_folder_on_this_computer_uses_its_own_separators() {
    let here = |style: FolderStyle| {
        let facts = PromptFacts {
            folder: Path::new("/home/me").join("Projects").join("shop"),
            is_elsewhere: false,
            ..facts()
        };
        let settings = PromptSettings {
            folder: style,
            ..hiding([PromptPart::Username])
        };
        text(&facts, &settings).replace("\n❯ ", "")
    };
    let expected = |parent: &str| PathBuf::from("~").join(parent).join("shop");
    assert_eq!(
        PathBuf::from(here(FolderStyle::WhenNeeded)),
        expected("Projects")
    );
    assert_eq!(PathBuf::from(here(FolderStyle::Always)), expected("P"));
    assert_eq!(here(FolderStyle::Name), "shop");
}

#[test]
fn a_drive_keeps_its_letter_and_colon() {
    let on_a_drive = PromptFacts {
        folder: r"C:\Windows\System32".into(),
        ..facts()
    };
    let settings = PromptSettings {
        folder: FolderStyle::Always,
        ..PromptSettings::default()
    };
    assert_eq!(text(&on_a_drive, &settings), "me C:/W/System32\n❯ ");
}

#[test]
fn parts_disappear_one_after_another_when_room_is_scarce() {
    let crowded = PromptFacts {
        folder: "/home/me/Projects/omegaTerm".into(),
        ..busy_facts()
    };
    let shown_at = |columns: usize| text_at(columns, &crowded, &everything_shown());
    let stages = [
        (
            58,
            "me ~/Projects/omegaTerm main exit 127 took 1m 12s 09:05",
        ),
        (50, "me ~/P/omegaTerm main exit 127 took 1m 12s 09:05"),
        (NARROW, "me ~/P/omegaTerm main exit 127 took 1m 12s"),
        (30, "me ~/P/omegaTerm main exit 127"),
        (29, "~/P/omegaTerm main exit 127"),
        (5, "~/P/omegaTerm main exit 127"),
    ];
    for (columns, line) in stages {
        assert_eq!(shown_at(columns), format!("{line}\n❯ "), "{columns}");
    }
}

#[test]
fn a_line_that_fits_exactly_loses_nothing() {
    let line = "me ~/code main exit 127 took 1m 12s";
    let whole = text_at(line.len(), &busy_facts(), &PromptSettings::default());
    assert_eq!(whole, format!("{line}\n❯ "));
    let too_narrow = text_at(line.len() - 1, &busy_facts(), &PromptSettings::default());
    assert_eq!(too_narrow, "me ~/code main exit 127\n❯ ");
}

#[test]
fn one_line_uses_half_of_the_width() {
    let deep = PromptFacts {
        folder: DEEP_FOLDER.into(),
        branch: Some("main".into()),
        ..facts()
    };
    let settings = PromptSettings {
        lines: PromptLines::One,
        ..PromptSettings::default()
    };
    let whole = "me ~/Projects/omegaTerm/crates/engine/src/command_line/session main ❯ ";
    assert_eq!(text_at(2 * whole.len(), &deep, &settings), whole);
    assert_eq!(
        text_at(2 * NARROW, &deep, &settings),
        "me ~/P/o/c/e/s/c/session main ❯ "
    );
}

#[test]
fn wide_characters_count_twice() {
    let wide = PromptFacts {
        folder: "/home/me/日本語/shop".into(),
        ..facts()
    };
    let usual = PromptSettings::default();
    assert_eq!(text_at(16, &wide, &usual), "me ~/日本語/shop\n❯ ");
    assert_eq!(text_at(15, &wide, &usual), "me ~/日/shop\n❯ ");
}

#[test]
fn control_characters_in_names_are_left_out() {
    let odd = PromptFacts {
        user: PromptUser::at_home("m\x1b\ne".into()),
        folder: "/tmp/a\x1b[31mb".into(),
        branch: Some("ma\x07in".into()),
        ..facts()
    };
    assert_eq!(usual_text(&odd), "me /tmp/a[31mb main\n❯ ");
}

#[test]
fn an_unknown_user_leaves_no_gap() {
    let nameless = PromptFacts {
        user: PromptUser::default(),
        ..facts()
    };
    assert_eq!(usual_text(&nameless), "~/code\n❯ ");
    assert_eq!(usual_text(&on_server(nameless)), "web1 ~/code\n❯ ");
}

#[test]
fn the_shells_own_prompt_wins() {
    let own = PromptFacts {
        shell_prompt: "\x01\x1b[31m\x02me> ".into(),
        ..on_server(busy_facts())
    };
    let settings = PromptSettings::default();
    let look = PromptLook {
        settings: &settings,
        columns: WIDE,
    };
    assert_eq!(own.text(&look), "\x1b[31mme> ");
}

#[test]
fn a_folder_elsewhere_is_shortened_with_its_own_home_and_slashes() {
    let home = Path::new("/home/me");
    let short = |folder: &str| short_folder_elsewhere(Path::new(folder), home);
    assert_eq!(short("/home/me"), "~");
    assert_eq!(short("/home/me/api/src"), "~/api/src");
    assert_eq!(short(r"\home\me\api"), "~/api");
    assert_eq!(short("/home/melanie"), "/home/melanie");
    assert_eq!(short("/"), "/");
    let without_home = short_folder_elsewhere(Path::new("/srv"), Path::new(""));
    assert_eq!(without_home, "/srv");
}

#[test]
fn users_and_servers_share_the_first_place() {
    let here = |user: &str| usual_text(&as_user(user, facts()));
    let there = |user: &str| usual_text(&on_server(as_user(user, facts())));
    assert_eq!(here("me"), "me ~/code\n❯ ");
    assert_eq!(here("bob"), "bob ~/code\n❯ ");
    assert_eq!(here("root"), "root ~/code\n# ");
    assert_eq!(there("Me"), "Me@web1 ~/code\n❯ ");
    assert_eq!(there("deploy"), "deploy@web1 ~/code\n❯ ");
    assert_eq!(there("root"), "root@web1 ~/code\n# ");
}

#[test]
fn only_the_own_name_can_be_hidden() {
    let hidden = hiding([PromptPart::Username]);
    let here = |user: &str| text(&as_user(user, facts()), &hidden);
    let there = |user: &str| text(&on_server(as_user(user, facts())), &hidden);
    assert_eq!(here("me"), "~/code\n❯ ");
    assert_eq!(here("ME"), "~/code\n❯ ");
    assert_eq!(here("bob"), "bob ~/code\n❯ ");
    assert_eq!(here("root"), "root ~/code\n# ");
    assert_eq!(there("me"), "web1 ~/code\n❯ ");
    assert_eq!(there("deploy"), "deploy@web1 ~/code\n❯ ");
}

#[test]
fn a_narrow_pane_still_names_other_users_and_servers() {
    let there = |user: &str| {
        let facts = on_server(as_user(user, facts()));
        text_at(5, &facts, &PromptSettings::default())
    };
    assert_eq!(there("me"), "web1 ~/code\n❯ ");
    assert_eq!(there("deploy"), "deploy@web1 ~/code\n❯ ");
}

#[test]
fn an_administrator_from_the_start_is_still_an_administrator() {
    let root = PromptFacts {
        user: PromptUser::at_home("root".into()),
        ..facts()
    };
    let without_symbol = PromptSettings {
        symbol: PromptSymbol::try_from(String::new()).unwrap(),
        ..hiding([PromptPart::Username])
    };
    assert_eq!(text(&root, &without_symbol), "root ~/code\n# ");
}

#[test]
fn every_part_has_its_own_colour() {
    let prompt = written(&on_server(busy_facts()), &everything_shown());
    let role = |text: &str| role_in(&prompt.line, text);
    assert_eq!(role("me@"), ColourRole::QuietText);
    assert_eq!(role("web1"), ColourRole::FishColorHost);
    assert_eq!(role("~/code"), ColourRole::FishColorCwd);
    assert_eq!(role("main"), ColourRole::Magenta);
    assert_eq!(role("exit 127"), ColourRole::FishColorStatus);
    assert_eq!(role("took 1m 12s"), ColourRole::QuietText);
    assert_eq!(role("09:05"), ColourRole::QuietText);
}

#[test]
fn chosen_colours_reach_the_words_but_never_the_warnings() {
    let settings = PromptSettings {
        colors: [
            (PromptPart::Username, PromptColour::Blue),
            (PromptPart::Folder, PromptColour::Cyan),
        ]
        .into(),
        ..PromptSettings::default()
    };
    let line_of = |user: &str| written(&as_user(user, facts()), &settings).line;
    assert_eq!(role_in(&line_of("me"), "me"), ColourRole::Blue);
    assert_eq!(role_in(&line_of("me"), "~/code"), ColourRole::Cyan);
    assert_eq!(role_in(&line_of("bob"), "bob"), ColourRole::Foreground);
    assert_eq!(role_in(&line_of("root"), "root"), ColourRole::Red);
}

#[test]
fn the_symbol_turns_red_after_a_failure_even_when_the_failure_is_hidden() {
    let symbol_after = |status: i32| {
        let facts = PromptFacts {
            last_status: Some(ExitStatus(status)),
            ..facts()
        };
        written(&facts, &hiding([PromptPart::Exit])).symbol.unwrap()
    };
    assert_eq!(symbol_after(0).role, ColourRole::FishColorNormal);
    assert_eq!(symbol_after(1).role, ColourRole::Red);
}

fn with_changes(changes: GitChanges) -> PromptFacts {
    PromptFacts {
        changes: Some(changes),
        branch: Some("main".into()),
        ..facts()
    }
}

const ALL_CHANGES: GitChanges = GitChanges {
    has_changed_files: true,
    to_push: 2,
    to_pull: 1,
};

#[test]
fn changes_stand_directly_behind_the_branch() {
    let shown = |changes| usual_text(&with_changes(changes));
    assert_eq!(shown(ALL_CHANGES), "me ~/code main* ↑2 ↓1\n❯ ");
    let only_commits = GitChanges {
        has_changed_files: false,
        ..ALL_CHANGES
    };
    assert_eq!(shown(only_commits), "me ~/code main ↑2 ↓1\n❯ ");
    assert_eq!(shown(GitChanges::default()), "me ~/code main\n❯ ");
}

#[test]
fn changes_away_from_the_branch_stand_on_their_own() {
    let settings = PromptSettings {
        parts: PromptOrder::default().with_part_at(PromptPart::Changes, 0),
        ..PromptSettings::default()
    };
    let shown = text(&with_changes(ALL_CHANGES), &settings);
    assert_eq!(shown, "* ↑2 ↓1 me ~/code main\n❯ ");
    let without_branch = hiding([PromptPart::Branch]);
    let shown = text(&with_changes(ALL_CHANGES), &without_branch);
    assert_eq!(shown, "me ~/code * ↑2 ↓1\n❯ ");
}

#[test]
fn changes_are_yellow_and_can_be_hidden_and_recoloured() {
    let facts = with_changes(ALL_CHANGES);
    let line = written(&facts, &PromptSettings::default()).line;
    assert_eq!(role_in(&line, "*"), ColourRole::Yellow);
    assert_eq!(role_in(&line, "↑2"), ColourRole::Yellow);

    let blue = PromptSettings {
        colors: [(PromptPart::Changes, PromptColour::Blue)].into(),
        ..PromptSettings::default()
    };
    let line = written(&facts, &blue).line;
    assert_eq!(role_in(&line, "↓1"), ColourRole::Blue);
    let hidden = hiding([PromptPart::Changes]);
    assert_eq!(text(&facts, &hidden), "me ~/code main\n❯ ");
}

#[test]
fn the_arrows_and_then_the_mark_go_last() {
    let facts = with_changes(ALL_CHANGES);
    let first_line = |columns| {
        let shown = text_at(columns, &facts, &PromptSettings::default());
        shown.lines().next().unwrap().to_owned()
    };
    let as_little_as_possible = ["~/code main* ↑2 ↓1", "~/code main*", "~/code main"];
    for line in as_little_as_possible {
        assert_eq!(first_line(line.chars().count()), line);
    }
    assert_eq!(first_line(1), "~/code main");
}

#[test]
fn the_sample_shows_every_part_and_each_part_alone() {
    let shown = WrittenPrompt::sample(&everything_shown());
    let line: String = shown.line.iter().map(|word| word.text.as_str()).collect();
    let everything = "robin ~/Projects/omegaTerm main* ↑2 exit 127 took 42s 09:41";
    assert_eq!(line, everything);
    assert_eq!(shown.symbol.unwrap().text, "❯");
    let samples = PromptPart::ALL.iter().copied();
    let samples: Vec<_> = samples.filter_map(WrittenPrompt::sample_of).collect();
    assert_eq!(samples, ["* ↑2", "exit 127", "took 42s", "09:41"]);
}
