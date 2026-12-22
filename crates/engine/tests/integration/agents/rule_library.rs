use std::fs;
use std::path::Path;

use omegaterm_engine::agents::rules::{RuleFolders, RuleLibrary, ScreenReading};
use omegaterm_engine::contract::agents::{AgentId, ScreenFacts};
use tempfile::TempDir;

use super::stage::{built_in_catalogue, built_in_library, screen_text};

const AGENTS_THAT_RECOGNISE_IDLE: [&str; 12] = [
    "amp", "claude", "cline", "codex", "devin", "grok", "hermes", "kiro", "letta", "maki", "muse",
    "qwen",
];

struct ThreeFolders {
    _root: TempDir,
    folders: RuleFolders,
}

impl ThreeFolders {
    fn new() -> Self {
        let root = TempDir::new().unwrap();
        let folders = RuleFolders {
            built_in: root.path().join("built-in"),
            downloaded: root.path().join("downloaded"),
            own: root.path().join("own"),
        };
        for folder in [&folders.built_in, &folders.downloaded, &folders.own] {
            fs::create_dir(folder).unwrap();
        }
        Self {
            _root: root,
            folders,
        }
    }

    fn load(&self) -> RuleLibrary {
        RuleLibrary::load(&built_in_catalogue(), &self.folders)
    }

    fn answer(&self) -> Option<ScreenReading> {
        let rules = self.load();
        let facts = ScreenFacts {
            live_bottom: screen_text("anything"),
            ..ScreenFacts::default()
        };
        let agent = AgentId("claude".into());
        rules.rules_for(&agent).map(|rules| rules.read(&facts))
    }
}

fn rules(version: &str, state: &str) -> String {
    format!(
        "id = 'claude'\nversion = '{version}'\n[[rules]]\nid = 'rule'\nstate = '{state}'\ncontains = ['anything']"
    )
}

fn write_rules(folder: &Path, text: &str) {
    fs::write(folder.join("claude.toml"), text).unwrap();
}

#[test]
fn all_built_in_rules_load_for_all_agents() {
    let catalogue = built_in_catalogue();
    let library = built_in_library(&catalogue);

    assert_eq!(library.problems(), []);
    for description in catalogue.descriptions() {
        assert!(library.rules_for(&description.id).is_some());
    }
}

#[test]
fn twelve_agents_can_be_recognised_as_idle() {
    let catalogue = built_in_catalogue();
    let library = built_in_library(&catalogue);
    let mut agents: Vec<&str> = catalogue
        .descriptions()
        .filter(|description| {
            let rules = library.rules_for(&description.id).unwrap();
            rules.can_recognise_idle()
        })
        .map(|description| description.id.0.as_str())
        .collect();
    agents.sort_unstable();

    assert_eq!(agents, AGENTS_THAT_RECOGNISE_IDLE);
}

#[test]
fn the_newer_of_downloaded_and_built_in_rules_wins() {
    let places = ThreeFolders::new();
    write_rules(&places.folders.built_in, &rules("2026.2", "idle"));
    assert_eq!(places.answer(), Some(ScreenReading::Idle));

    write_rules(&places.folders.downloaded, &rules("2026.1", "working"));
    assert_eq!(places.answer(), Some(ScreenReading::Idle));

    write_rules(&places.folders.downloaded, &rules("2026.10", "working"));
    assert_eq!(places.answer(), Some(ScreenReading::Working));
}

#[test]
fn own_rules_win_whatever_their_version() {
    let places = ThreeFolders::new();
    write_rules(&places.folders.built_in, &rules("2026.2", "idle"));
    write_rules(&places.folders.downloaded, &rules("2026.3", "working"));
    write_rules(&places.folders.own, &rules("1", "blocked"));

    assert_eq!(places.answer(), Some(ScreenReading::NeedsYou));
}

#[test]
fn broken_files_are_reported_and_the_next_best_rules_stay() {
    let places = ThreeFolders::new();
    write_rules(&places.folders.built_in, &rules("2026.2", "idle"));
    write_rules(
        &places.folders.downloaded,
        "id = 'claude'\nmin_engine_version = 4",
    );
    write_rules(&places.folders.own, "id = 'claude");

    assert_eq!(places.answer(), Some(ScreenReading::Idle));
    assert_eq!(places.load().problems().len(), 2);
}

#[test]
fn own_rules_for_an_unknown_agent_are_reported() {
    let places = ThreeFolders::new();
    let text = rules("1", "idle").replace("claude", "nobody");
    write_rules(&places.folders.own, &text);

    let library = places.load();
    assert_eq!(library.problems().len(), 1);
    assert_eq!(library.problems()[0].file, "nobody");
}

#[test]
fn an_agent_without_any_rules_has_none() {
    assert_eq!(ThreeFolders::new().answer(), None);
}
