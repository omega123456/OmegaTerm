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
    for agent in ["codex", "grok", "agy", "pi", "opencode"] {
        let login = Login::of(agent);
        login.write("tui.jsonc", "{}");
        login.change(HookChange::Update, "/apps/omegaterm");
        assert_eq!(login.all_files(), ["tui.jsonc"], "{agent}");
        assert_eq!(login.text("tui.jsonc"), "{}");
    }
}

#[test]
fn removing_a_hook_leaves_nothing_of_it_behind() {
    for agent in ["codex", "grok", "agy", "pi", "opencode"] {
        let login = Login::of(agent);
        login.change(HookChange::Add, "/apps/omegaterm");
        login.change(HookChange::Remove, "/apps/omegaterm");
        for name in login.all_files() {
            let file = login.file(&name);
            let is_empty = match file.is_dir() {
                true => fs::read_dir(&file).unwrap().next().is_none(),
                false => login.json(&name) == json!({}),
            };
            assert!(is_empty, "{agent}: {name}");
        }
    }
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

#[cfg(unix)]
mod on_a_mac {
    use std::os::unix::fs::{PermissionsExt as _, symlink};
    use std::process::Command;

    use super::*;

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
        fs::write(&program, "#!/bin/sh\necho \"$@\"\n").unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        codex.change(HookChange::Add, program.to_str().unwrap());

        let shown = run_hook(
            &codex,
            "hooks.json",
            "/hooks/UserPromptSubmit/0/hooks/0/command",
        );

        assert_eq!(shown, "report-conversation codex\n");
    }
}
