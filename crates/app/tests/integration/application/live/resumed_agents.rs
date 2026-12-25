use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use gpui::TestAppContext;
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::agents::AgentId;
use omegaterm_engine::contract::layout::PaneAgent;
use omegaterm_engine::contract::settings::{SettingChange, SettingsRequest};
use omegaterm_engine::folders::{BundledFolders, PersonalFolders};
use tempfile::TempDir;

use super::live_app::{LiveApp, full_path};

const PROMPT: &str = "a-private-prompt";
const START_FILE: &str = "path=($HOME/bin $path)\nunset CLAUDE_CONFIG_DIR\n";
const CONVERSATION: &str = "conversation-1";
const PRETEND_CLAUDE: &str = r#"echo started $argv >> $HOME/starts
mkdir -p $HOME/.claude/sessions $HOME/.claude/projects/here
echo > $HOME/.claude/projects/here/conversation-1.jsonl
set started (date +%s)999
set numbers "\"pid\":$fish_pid,\"startedAt\":$started"
echo "{$numbers,\"sessionId\":\"conversation-1\"}" > $HOME/.claude/sessions/$fish_pid.json
read answer
"#;

struct Stage {
    home: PathBuf,
    _files: TempDir,
}

impl Stage {
    fn new() -> Self {
        let files = TempDir::new().unwrap();
        let home = full_path(files.path());
        fs::create_dir(home.join("bin")).unwrap();
        fs::write(home.join(".zshrc"), START_FILE).unwrap();
        fs::write(home.join("pretend-claude"), PRETEND_CLAUDE).unwrap();
        write_program(&home.join("bin/claude"));
        Self {
            home,
            _files: files,
        }
    }

    fn starts(&self) -> String {
        fs::read_to_string(self.home.join("starts")).unwrap_or_default()
    }

    fn saved_layout(&self) -> String {
        let folders = PersonalFolders::in_home(&self.home);
        fs::read_to_string(folders.layout_file()).unwrap()
    }
}

fn write_program(program: &Path) {
    let fish = BundledFolders::of_current_program().unwrap().fish_program();
    let text = format!(
        "#!/bin/bash\nexec -a claude '{}' --no-config \"$HOME/pretend-claude\" \"$@\"\n",
        fish.display()
    );
    fs::write(program, text).unwrap();
    fs::set_permissions(program, fs::Permissions::from_mode(0o755)).unwrap();
}

fn claude() -> PaneAgent {
    PaneAgent {
        agent: AgentId("claude".into()),
        launcher: "claude".into(),
        conversation: Some(CONVERSATION.into()),
    }
}

fn agent_in(application: &Application) -> Option<PaneAgent> {
    application
        .workspace()
        .focused_pane()
        .unwrap()
        .agent
        .clone()
}

fn end_with_a_remembered_agent(mut app: LiveApp<'_>) {
    let pane = app.focused_pane();
    app.change(|application, cx| {
        application.change_with(
            |workspace| workspace.with_pane_agent(pane, Some(claude())),
            cx,
        );
    });
    app.end();
}

#[gpui::test]
fn the_layout_keeps_the_agent_but_not_its_prompt(cx: &mut TestAppContext) {
    let stage = Stage::new();
    let mut app = LiveApp::start_in(&stage.home, cx);
    app.wait_for_every_shell();

    app.enter(&format!("claude {PROMPT}"));
    app.wait_until("the agent is remembered", |application| {
        agent_in(application) == Some(claude())
    });
    app.end();

    let layout = stage.saved_layout();
    assert!(layout.contains(CONVERSATION));
    assert!(!layout.contains(PROMPT));
}

#[gpui::test]
fn an_agent_continues_its_conversation_after_a_restart(cx: &mut TestAppContext) {
    let stage = Stage::new();
    end_with_a_remembered_agent(LiveApp::start_in(&stage.home, cx));

    let mut app = LiveApp::start_in(&stage.home, cx);
    app.wait_until("the agent runs again", |_| {
        stage.starts().contains("started --resume conversation-1")
    });
    app.end();

    assert!(stage.saved_layout().contains(CONVERSATION));
}

#[gpui::test]
fn no_agent_starts_after_a_restart_when_resuming_is_switched_off(cx: &mut TestAppContext) {
    let stage = Stage::new();
    let mut app = LiveApp::start_in(&stage.home, cx);
    app.change(|application, _| {
        let change = SettingChange::ResumeAgents(false);
        application.change_settings(SettingsRequest::Change(change));
    });
    app.wait_until("the setting is off", |application| {
        !application.settings().general.resume_agents
    });
    end_with_a_remembered_agent(app);

    let mut app = LiveApp::start_in(&stage.home, cx);
    app.wait_until("the agent is forgotten", |application| {
        agent_in(application).is_none()
    });
    app.wait_for_every_shell();
    app.end();

    assert_eq!(stage.starts(), "");
}
