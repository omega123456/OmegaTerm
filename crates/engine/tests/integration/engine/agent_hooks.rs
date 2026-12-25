use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use crossbeam_channel::{Receiver, unbounded};
use omegaterm_engine::contract::agent_hooks::{AgentHook, AgentHookRequest, HookState};
use omegaterm_engine::contract::agents::AgentId;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::engine::{Engine, EnginePlaces};
use omegaterm_engine::folders::{BundledFolders, PersonalFolders};
use tempfile::TempDir;

const LONGEST_WAIT: Duration = Duration::from_secs(5);

struct Stage {
    home: TempDir,
}

struct RunningApp {
    engine: Engine,
    events: Receiver<Event>,
}

fn codex() -> AgentId {
    AgentId("codex".into())
}

impl Stage {
    fn with_logins(folders: &[&str]) -> Self {
        let home = TempDir::new().unwrap();
        for folder in folders {
            fs::create_dir(home.path().join(folder)).unwrap();
        }
        Self { home }
    }

    fn codex_hooks(&self) -> PathBuf {
        self.home.path().join(".codex/hooks.json")
    }

    fn start(&self) -> RunningApp {
        RunningApp::start(self.home.path())
    }
}

impl RunningApp {
    fn start(home: &Path) -> Self {
        let (sender, events) = unbounded();
        let places = EnginePlaces {
            folders: PersonalFolders::in_home(home),
            bundled: BundledFolders::of_current_program().unwrap(),
            rule_publisher: None,
        };
        let receiver = Arc::new(move |event| {
            let _ = sender.send(event);
        });
        let engine = Engine::open(places, receiver).unwrap().engine;
        Self { engine, events }
    }

    fn next_hooks(&self) -> Vec<AgentHook> {
        std::iter::from_fn(|| self.events.recv_timeout(LONGEST_WAIT).ok())
            .find_map(|event| match event {
                Event::AgentHooksChanged(hooks) => Some(hooks),
                _ => None,
            })
            .expect("waited in vain for the hooks")
    }

    fn answer(&self, request: AgentHookRequest) -> AgentHook {
        self.engine.request(Request::AgentHooks(request));
        let hooks = self.next_hooks();
        hooks
            .into_iter()
            .find(|hook| hook.agent == codex())
            .unwrap()
    }
}

#[test]
fn agents_on_this_computer_are_listed_with_what_they_need() {
    let stage = Stage::with_logins(&[".claude", ".codex"]);

    let hooks = stage.start().next_hooks();

    let states: Vec<_> = hooks
        .iter()
        .map(|hook| (hook.name.as_str(), hook.state))
        .collect();
    let expected = [
        ("Claude Code", HookState::NotNeeded),
        ("Codex", HookState::NotAnswered),
    ];
    assert_eq!(states, expected);
    assert!(hooks.iter().all(|hook| !hook.has_run));
}

#[test]
fn an_answer_changes_the_agents_settings_and_is_remembered() {
    let stage = Stage::with_logins(&[".codex"]);
    let app = stage.start();
    app.next_hooks();
    assert!(!stage.codex_hooks().exists());

    let added = app.answer(AgentHookRequest::Add(codex()));
    assert_eq!(added.state, HookState::Added);
    let text = fs::read_to_string(stage.codex_hooks()).unwrap();
    assert!(text.contains("report-conversation codex"));
    drop(app);

    let app = stage.start();
    assert_eq!(app.next_hooks()[0].state, HookState::Added);
    let removed = app.answer(AgentHookRequest::Remove(codex()));
    assert_eq!(removed.state, HookState::Declined);
    let text = fs::read_to_string(stage.codex_hooks()).unwrap();
    assert!(!text.contains("report-conversation"));
}

#[test]
fn a_declined_hook_changes_nothing() {
    let stage = Stage::with_logins(&[".codex"]);
    let app = stage.start();
    app.next_hooks();

    let declined = app.answer(AgentHookRequest::Decline(codex()));

    assert_eq!(declined.state, HookState::Declined);
    assert!(!stage.codex_hooks().exists());
}

#[test]
fn a_hook_that_cannot_be_added_says_why() {
    let stage = Stage::with_logins(&[".codex"]);
    fs::write(stage.codex_hooks(), "{ broken").unwrap();
    let app = stage.start();
    app.next_hooks();

    let hook = app.answer(AgentHookRequest::Add(codex()));

    assert_eq!(hook.state, HookState::NotAnswered);
    assert!(hook.problem.unwrap().contains("hooks.json"));
    assert_eq!(fs::read_to_string(stage.codex_hooks()).unwrap(), "{ broken");
}

#[cfg(unix)]
mod of_running_agents {
    use std::os::unix::fs::PermissionsExt as _;

    use omegaterm_engine::contract::identifiers::PaneId;
    use omegaterm_engine::contract::shells::{PaneLaunch, ShellId};
    use omegaterm_engine::contract::snapshot::PaneSize;

    use super::*;

    const START_FILE: &str = "path=($HOME/bin $path)\n";

    fn write_pretend_codex(home: &Path) {
        let fish = BundledFolders::of_current_program().unwrap().fish_program();
        let program = home.join("bin/codex");
        let text = format!(
            "#!/bin/bash\nexec -a codex '{}' --no-config -c 'read answer'\n",
            fish.display()
        );
        fs::create_dir(home.join("bin")).unwrap();
        fs::write(home.join(".zshrc"), START_FILE).unwrap();
        fs::write(&program, text).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn one_yes_covers_a_login_that_is_seen_later() {
        let stage = Stage::with_logins(&[".codex", "second-login"]);
        let home = stage.home.path();
        write_pretend_codex(home);
        let app = stage.start();
        app.next_hooks();
        app.answer(AgentHookRequest::Add(codex()));

        app.engine.request(Request::OpenPane {
            launch: PaneLaunch {
                pane: PaneId::unique(),
                shell: ShellId::Zsh,
                folder: home.into(),
                first_command: Some("CODEX_HOME=$HOME/second-login codex".into()),
                resumed_agent: None,
            },
            size: PaneSize::default(),
        });

        let hooks = app.next_hooks();
        assert!(hooks[0].has_run);
        let text = fs::read_to_string(home.join("second-login/hooks.json")).unwrap();
        assert!(text.contains("report-conversation codex"));
    }
}
