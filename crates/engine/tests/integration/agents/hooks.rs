use std::fs;
use std::path::{Path, PathBuf};

use omegaterm_engine::agents::catalogue::Catalogue;
use omegaterm_engine::agents::hooks::HookText;
use omegaterm_engine::agents::hooks::installer::{HookChange, HookInstaller, HookProblem};
use omegaterm_engine::contract::agents::AgentId;
use omegaterm_engine::folders::BundledFolders;
use serde_json::{Value, json};
use tempfile::TempDir;

use super::stage::built_in_catalogue;

const TOML_AGENT: &str = r#"
[[agents]]
id = "sample"
name = "Sample"
mark = "Sa"
programs = ["sample"]

[agents.resume]
arguments = "--resume {conversation}"
login = { folder = ".sample" }

[[agents.resume.hook.entries]]
file = "config.toml"
list = ["hooks"]
entry = '{ "event": "UserPromptSubmit", "command": {{command}}, "timeout": 5 }'
"#;

struct Login {
    folder: TempDir,
    agent: AgentId,
    catalogue: Catalogue,
}

impl Login {
    fn of(agent: &str) -> Self {
        Self::with(agent, built_in_catalogue())
    }

    fn with(agent: &str, catalogue: Catalogue) -> Self {
        Self {
            folder: TempDir::new().unwrap(),
            agent: AgentId(agent.into()),
            catalogue,
        }
    }

    fn file(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.file(name), text).unwrap();
    }

    fn text(&self, name: &str) -> String {
        fs::read_to_string(self.file(name)).unwrap()
    }

    fn json(&self, name: &str) -> Value {
        serde_json::from_str(&self.text(name)).unwrap()
    }

    fn try_change(&self, change: HookChange, program: &str) -> Result<(), HookProblem> {
        let rules = self.catalogue.hook_rules(&self.agent).unwrap();
        let bundled = BundledFolders::of_current_program().unwrap();
        let text = HookText::new(Path::new(program), &self.agent).answering_as(rules);
        let installer = HookInstaller {
            rules,
            templates: &bundled.agent_hooks(),
            text: &text,
        };
        installer.change_in(self.folder.path(), change)
    }

    fn change(&self, change: HookChange, program: &str) {
        self.try_change(change, program).unwrap();
    }

    fn all_files(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.folder.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

fn agents_with_a_hook() -> Vec<String> {
    let catalogue = built_in_catalogue();
    let agents = catalogue.descriptions().map(|agent| &agent.id);
    agents
        .filter(|agent| catalogue.hook_rules(agent).is_some())
        .map(|agent| agent.0.clone())
        .collect()
}

fn hooks_naming(settings: &Value, program: &str) -> usize {
    settings.to_string().matches(program).count()
}

const CODEX_SETTINGS: &str = r#"{
  // My own hooks
  "hooks": {
    "UserPromptSubmit": [
      { "hooks": [{ "type": "command", "command": "say hello" }] }, // greeting
    ],
    "Stop": []
  }
}
"#;

#[test]
fn a_hook_is_added_beside_the_hooks_and_comments_of_the_person() {
    let login = Login::of("codex");
    login.write("hooks.json", CODEX_SETTINGS);

    login.change(HookChange::Add, "/apps/omegaterm");
    let once = login.text("hooks.json");
    login.change(HookChange::Add, "/apps/omegaterm");

    assert_eq!(login.text("hooks.json"), once);
    assert!(once.contains("// My own hooks"));
    assert!(once.contains("// greeting"));
    let own = once.find("report-conversation codex").unwrap();
    assert!(once.find("say hello").unwrap() < own);

    login.change(HookChange::Remove, "/apps/omegaterm");
    let removed = login.text("hooks.json");
    assert!(removed.contains("say hello"));
    assert!(removed.contains("// My own hooks"));
    assert!(!removed.contains("report-conversation"));
}

#[test]
fn a_moved_program_is_updated_in_its_place() {
    let login = Login::of("codex");
    login.change(HookChange::Add, "/old/omegaterm");
    let with_another = login.text("hooks.json").replace(
        "\"UserPromptSubmit\": [",
        "\"UserPromptSubmit\": [{ \"hooks\": [] },",
    );
    login.write("hooks.json", &with_another);

    login.change(HookChange::Update, "/new/omegaterm");

    let settings = login.json("hooks.json");
    let entries = settings["hooks"]["UserPromptSubmit"].as_array().unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0], json!({ "hooks": [] }));
    assert_eq!(hooks_naming(&settings, "/old/"), 0);
    assert!(hooks_naming(&entries[1], "/new/") > 0);
}

#[test]
fn an_update_never_brings_back_a_hook_that_the_person_removed() {
    for agent in agents_with_a_hook() {
        let login = Login::of(&agent);
        login.write("tui.jsonc", "{}");
        login.change(HookChange::Update, "/apps/omegaterm");
        assert_eq!(login.all_files(), ["tui.jsonc"], "{agent}");
        assert_eq!(login.text("tui.jsonc"), "{}");
    }
}

fn text_of_all_files(folder: &Path) -> String {
    let mut text = String::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        text += &match path.is_dir() {
            true => text_of_all_files(&path),
            false => fs::read_to_string(&path).unwrap(),
        };
    }
    text
}

#[test]
fn claude_observes_switches_without_taking_over_worktree_creation() {
    const SETTINGS: &str = "settings.json";
    const PROGRAM: &str = "/apps/omegaterm";
    let login = Login::of("claude");
    let own = json!({"hooks":{"PostToolUse":[{"hooks":[{"type":"command","command":"mine"}]}]}});
    login.write(SETTINGS, &own.to_string());
    login.change(HookChange::Add, PROGRAM);
    let hooks = &login.json(SETTINGS)["hooks"];
    assert_eq!(hooks_naming(hooks, "report-conversation claude"), 3);
    assert!(hooks.get("WorktreeCreate").is_none());
    assert_eq!(
        hooks["PostToolUse"][1]["matcher"],
        "^(EnterWorktree|ExitWorktree)$"
    );
    assert!(hooks["SessionStart"].is_array());
    assert!(hooks["CwdChanged"].is_array());
    login.change(HookChange::Remove, PROGRAM);
    assert_eq!(login.json(SETTINGS), own);
}

#[test]
fn every_hook_names_the_program_once_added_and_stays_the_same_when_added_again() {
    for agent in agents_with_a_hook() {
        let login = Login::of(&agent);
        login.change(HookChange::Add, "/apps/omegaterm");
        let once = text_of_all_files(login.folder.path());
        assert!(once.contains("/apps/omegaterm"), "{agent}");
        assert!(
            once.contains(&format!("report-conversation {agent}")),
            "{agent}"
        );
        assert!(!once.contains("{{"), "{agent}: {once}");

        login.change(HookChange::Add, "/apps/omegaterm");
        assert_eq!(text_of_all_files(login.folder.path()), once, "{agent}");

        login.change(HookChange::Update, "/new/omegaterm");
        let updated = text_of_all_files(login.folder.path());
        assert!(!updated.contains("/apps/omegaterm"), "{agent}");
    }
}

#[test]
fn removing_a_hook_leaves_nothing_of_it_behind() {
    for agent in agents_with_a_hook() {
        let login = Login::of(&agent);
        login.change(HookChange::Add, "/apps/omegaterm");
        login.change(HookChange::Remove, "/apps/omegaterm");
        let left = text_of_all_files(login.folder.path());
        assert!(!left.contains("omegaterm"), "{agent}: {left}");
    }
    let maki = Login::of("maki");
    maki.change(HookChange::Add, "/apps/omegaterm");
    maki.change(HookChange::Remove, "/apps/omegaterm");
    assert!(maki.file("site/pack").exists());
    assert!(!maki.file("site/pack/omegaterm").exists());
}

#[test]
fn a_new_settings_file_starts_as_the_agent_expects() {
    let cursor = Login::of("cursor");
    cursor.change(HookChange::Add, "/apps/omegaterm");
    assert_eq!(cursor.json("hooks.json")["version"], 1);

    let muse = Login::of("muse");
    muse.change(HookChange::Add, "/apps/omegaterm");
    assert_eq!(muse.json("settings.json")["schema_version"], 1);
}

#[test]
fn several_entries_in_one_file_are_all_added() {
    let devin = Login::of("devin");
    devin.change(HookChange::Add, "/apps/omegaterm");
    let hooks = &devin.json("config.json")["hooks"];
    assert_eq!(hooks["UserPromptSubmit"].as_array().unwrap().len(), 1);
    assert_eq!(hooks["Stop"].as_array().unwrap().len(), 1);
}

#[test]
fn a_damaged_or_unexpected_file_is_left_as_it_is() {
    for text in ["{ \"hooks\": ", "[]", "{ \"hooks\": [] }", "{ hooks: {} }"] {
        let login = Login::of("codex");
        login.write("hooks.json", text);
        for change in [HookChange::Add, HookChange::Remove] {
            assert!(
                login.try_change(change, "/apps/omegaterm").is_err(),
                "{text}"
            );
        }
        assert_eq!(login.text("hooks.json"), text);
    }
}

#[test]
fn nothing_is_written_when_one_of_several_files_is_damaged() {
    let login = Login::of("opencode");
    login.write("cli.json", "{ broken");

    let problem = login
        .try_change(HookChange::Add, "/apps/omegaterm")
        .unwrap_err();

    assert!(problem.to_string().contains("cli.json"));
    assert_eq!(login.all_files(), ["cli.json"]);
}

#[test]
fn a_foreign_file_with_our_name_is_left_as_it_is() {
    let login = Login::of("grok");
    fs::create_dir(login.file("hooks")).unwrap();
    login.write("hooks/omegaterm.json", "{}");

    assert!(
        login
            .try_change(HookChange::Add, "/apps/omegaterm")
            .is_err()
    );
    assert!(
        login
            .try_change(HookChange::Remove, "/apps/omegaterm")
            .is_err()
    );
    assert_eq!(login.text("hooks/omegaterm.json"), "{}");
}

#[test]
fn an_empty_settings_file_can_be_used() {
    let login = Login::of("agy");
    login.write("hooks.json", "");

    login.change(HookChange::Add, "/apps/omegaterm");

    let hooks = &login.json("hooks.json")["omegaterm"]["PreInvocation"];
    assert!(
        hooks[0]["command"]
            .as_str()
            .unwrap()
            .contains("report-conversation agy")
    );
}

#[test]
fn a_login_that_does_not_exist_is_not_created() {
    let login = Login::of("codex");
    let folder = login.folder.path().to_path_buf();
    fs::remove_dir(&folder).unwrap();

    login.change(HookChange::Add, "/apps/omegaterm");

    assert!(!folder.exists());
}

#[test]
fn opencode_keeps_its_plugins_and_waits_until_it_has_moved_its_settings() {
    let login = Login::of("opencode");
    login.write("tui.json", "{}");
    login.write("tui.jsonc", r#"{ "plugin": ["other"] }"#);
    login.change(HookChange::Add, "/apps/omegaterm");
    let plugins = &login.json("tui.jsonc")["plugin"];
    assert_eq!(
        *plugins,
        json!(["other", "./omegaterm-conversation/tui.js"])
    );
    assert!(!login.file("cli.json").exists());

    login.write("cli.json", "{}");
    login.change(HookChange::Add, "/apps/omegaterm");
    let plugins = &login.json("cli.json")["plugins"];
    assert_eq!(*plugins, json!(["./omegaterm-conversation"]));
}

#[test]
fn pi_updates_an_approved_hook_without_adding_a_missing_one() {
    const HOOK_FILE: &str = "extensions/omegaterm-conversation.ts";
    const UNRELATED_FILE: &str = "extensions/other.ts";
    const PROGRAM: &str = "/apps/omegaterm";
    let login = Login::of("pi");
    fs::create_dir(login.file("extensions")).unwrap();
    login.write(UNRELATED_FILE, "export default function () {}\n");
    login.change(HookChange::Update, PROGRAM);
    assert!(!login.file(HOOK_FILE).exists());
    login.write(HOOK_FILE, "// omegaterm report-conversation pi\n");
    login.change(HookChange::Update, PROGRAM);

    assert_eq!(login.text(HOOK_FILE).matches("ctx.cwd").count(), 2);
    assert_eq!(
        login.text(UNRELATED_FILE),
        "export default function () {}\n"
    );
}

#[test]
fn a_program_path_with_quotes_is_written_safely() {
    let login = Login::of("pi");
    login.change(HookChange::Add, "/apps/it's \"mine\"/omegaterm");
    let plugin = login.text("extensions/omegaterm-conversation.ts");
    assert!(plugin.contains(r#"const PROGRAM = "/apps/it's \"mine\"/omegaterm";"#));
}

#[test]
fn a_hook_in_a_toml_file_keeps_everything_else() {
    const SETTINGS: &str =
        "# Mine\nmodel = \"fast\"\n\n[[hooks]]\nevent = \"Stop\"\ncommand = \"say done\"\n";
    let catalogue = Catalogue::from_text(TOML_AGENT).unwrap();
    let login = Login::with("sample", catalogue);
    login.write("config.toml", SETTINGS);

    login.change(HookChange::Update, "/apps/omegaterm");
    assert_eq!(login.text("config.toml"), SETTINGS);

    login.change(HookChange::Add, "/old/omegaterm");
    login.change(HookChange::Add, "/new/omegaterm");
    let added = login.text("config.toml");
    assert!(added.starts_with(SETTINGS), "{added}");
    assert_eq!(added.matches("[[hooks]]").count(), 2);
    assert!(added.contains("/new/omegaterm") && !added.contains("/old/omegaterm"));

    login.change(HookChange::Remove, "/apps/omegaterm");
    assert_eq!(login.text("config.toml"), SETTINGS);

    for text in ["hooks = 3\n", "hooks = [1]\n", "broken"] {
        login.write("config.toml", text);
        assert!(
            login
                .try_change(HookChange::Add, "/apps/omegaterm")
                .is_err()
        );
        assert_eq!(login.text("config.toml"), text);
    }
}

struct YamlCase {
    before: &'static str,
    added: &'static str,
}

const YAML_CASES: [YamlCase; 6] = [
    YamlCase {
        before: "model: fast # mine\n",
        added: "model: fast # mine\nplugins:\n  enabled:\n    - omegaterm-conversation\n",
    },
    YamlCase {
        before: "plugins:\n  enabled:\n    - other # keep\nmodel: fast\n",
        added: "plugins:\n  enabled:\n    - omegaterm-conversation\n    - other # keep\nmodel: fast\n",
    },
    YamlCase {
        before: "plugins:\n  enabled:\n  - other\n  disabled:\n  - third\n",
        added: "plugins:\n  enabled:\n  - omegaterm-conversation\n  - other\n  disabled:\n  - third\n",
    },
    YamlCase {
        before: "plugins:\n    enabled: []\n",
        added: "plugins:\n    enabled:\n      - omegaterm-conversation\n",
    },
    YamlCase {
        before: "plugins:\n  # none yet\n  disabled:\n    - third\n",
        added: "plugins:\n  enabled:\n    - omegaterm-conversation\n  # none yet\n  disabled:\n    - third\n",
    },
    YamlCase {
        before: "a: 1\nplugins:\nb: 2",
        added: "a: 1\nplugins:\n  enabled:\n    - omegaterm-conversation\nb: 2",
    },
];

#[test]
fn a_plugin_is_enabled_in_a_yaml_file_that_keeps_everything_else() {
    for YamlCase { before, added } in YAML_CASES {
        let login = Login::of("hermes");
        login.write("config.yaml", before);
        login.change(HookChange::Add, "/apps/omegaterm");
        assert_eq!(login.text("config.yaml"), added);
        login.change(HookChange::Add, "/apps/omegaterm");
        assert_eq!(login.text("config.yaml"), added);

        login.change(HookChange::Remove, "/apps/omegaterm");
        let removed = login.text("config.yaml");
        assert!(!removed.contains("omegaterm"), "{removed}");
        let kept = before.lines().filter(|line| !line.contains("enabled"));
        for line in kept {
            assert!(removed.contains(line), "{line} is missing in {removed}");
        }
    }
}

#[test]
fn a_yaml_file_that_is_written_another_way_is_left_as_it_is() {
    for text in [
        "plugins: { enabled: [other] }\n",
        "plugins:\n  enabled: [other]\n",
        "plugins:\n  - other\n",
        "{ plugins: {} }\n",
    ] {
        let login = Login::of("hermes");
        login.write("config.yaml", text);
        assert!(
            login
                .try_change(HookChange::Add, "/apps/omegaterm")
                .is_err(),
            "{text}"
        );
        assert_eq!(login.all_files(), ["config.yaml"]);
        assert_eq!(login.text("config.yaml"), text);
    }
}

#[cfg(unix)]
mod on_a_mac {
    use std::os::unix::fs::symlink;
    use std::process::Command;

    use super::*;
    use crate::scripts_to_run::write_program;

    #[test]
    fn a_linked_settings_file_stays_a_link() {
        let login = Login::of("codex");
        let elsewhere = TempDir::new().unwrap();
        let real_file = elsewhere.path().join("shared.json");
        fs::write(&real_file, "{}").unwrap();
        symlink(&real_file, login.file("hooks.json")).unwrap();

        login.change(HookChange::Add, "/apps/omegaterm");

        assert!(login.file("hooks.json").is_symlink());
        let shared = fs::read_to_string(&real_file).unwrap();
        assert!(shared.contains("report-conversation codex"));
    }

    #[test]
    fn a_link_that_leads_nowhere_is_left_as_it_is() {
        let login = Login::of("codex");
        symlink("/nowhere/at/all.json", login.file("hooks.json")).unwrap();

        assert!(
            login
                .try_change(HookChange::Add, "/apps/omegaterm")
                .is_err()
        );
        assert!(login.file("hooks.json").is_symlink());
    }

    fn run_hook(login: &Login, file: &str, pointer: &str) -> String {
        let settings = login.json(file);
        let command = settings.pointer(pointer).unwrap().as_str().unwrap();
        let output = Command::new("/bin/sh")
            .args(["-c", command])
            .output()
            .unwrap();
        assert!(output.status.success());
        assert!(output.stderr.is_empty());
        String::from_utf8(output.stdout).unwrap()
    }

    #[test]
    fn a_hook_stays_silent_when_omegaterm_is_gone() {
        let codex = Login::of("codex");
        codex.change(HookChange::Add, "/gone/it's/omegaterm");
        let command = "/hooks/UserPromptSubmit/0/hooks/0/command";
        assert_eq!(run_hook(&codex, "hooks.json", command), "");

        let antigravity = Login::of("agy");
        antigravity.change(HookChange::Add, "/gone/omegaterm");
        let command = "/omegaterm/PreInvocation/0/command";
        assert_eq!(run_hook(&antigravity, "hooks.json", command), "{}\n");
    }

    #[test]
    fn a_hook_starts_the_program_with_the_name_of_the_agent() {
        let codex = Login::of("codex");
        let program = codex.file("it's a program");
        write_program(&program, "#!/bin/sh\necho \"$@\"\n");
        codex.change(HookChange::Add, program.to_str().unwrap());

        let shown = run_hook(
            &codex,
            "hooks.json",
            "/hooks/UserPromptSubmit/0/hooks/0/command",
        );

        assert_eq!(shown, "report-conversation codex\n");
    }
}
