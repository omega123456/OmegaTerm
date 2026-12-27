use gpui::TestAppContext;
use omegaterm_engine::contract::agent_hooks::{AgentHook, AgentHookRequest, HookState};
use omegaterm_engine::contract::agents::AgentId;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::settings::Settings;

use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::WindowTester;

const CODEX_QUESTION: &str = "Let omegaTerm resume Codex after a restart? This adds a small hook to Codex's settings. Codex may then ask you to approve it.";
const PI_QUESTION: &str = "Let omegaTerm resume Pi after a restart? This adds a small hook to Pi's settings. The hook also reports Pi's current folder so the tab can show its worktree.";

fn hook(id: &str, name: &str) -> AgentHook {
    AgentHook {
        agent: AgentId(id.into()),
        name: name.into(),
        state: HookState::NotAnswered,
        asks_for_approval: id == "codex",
        has_run: true,
        problem: None,
    }
}

fn in_state(state: HookState, hook: AgentHook) -> AgentHook {
    AgentHook { state, ..hook }
}

#[gpui::test]
fn each_agent_that_runs_is_asked_about_once(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let codex = hook("codex", "Codex");
    let pi = hook("pi", "Pi");
    window.receive(Event::AgentHooksChanged(vec![codex.clone(), pi.clone()]));
    assert!(window.accessible("Status", CODEX_QUESTION).is_some());

    window.click("Add hook");
    let add = Request::AgentHooks(AgentHookRequest::Add(codex.agent.clone()));
    assert!(window.has_sent(|request| *request == add));

    let added = in_state(HookState::Added, codex);
    window.receive(Event::AgentHooksChanged(vec![added.clone(), pi.clone()]));
    assert!(window.accessible("Status", PI_QUESTION).is_some());

    window.click("Not now");
    let decline = Request::AgentHooks(AgentHookRequest::Decline(pi.agent.clone()));
    assert!(window.has_sent(|request| *request == decline));

    let declined = in_state(HookState::Declined, pi);
    window.receive(Event::AgentHooksChanged(vec![added, declined]));
    assert!(!window.is_on_screen("notice-strip"));
}

#[gpui::test]
fn claude_can_report_worktrees_even_when_resume_is_off(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let mut settings = Settings::default();
    settings.general.resume_agents = false;
    window.receive(Event::SettingsChanged(settings.into()));
    let claude = hook("claude", "Claude Code");
    window.receive(Event::AgentHooksChanged(vec![claude.clone()]));
    let question = "Show Claude Code's worktree in tabs and panes? This adds a hook to Claude Code's settings that reports its current folder. Claude Code can resume without it.";
    assert!(window.accessible("Status", question).is_some());
    window.click("Not now");
    let decline = Request::AgentHooks(AgentHookRequest::Decline(claude.agent.clone()));
    assert!(window.has_sent(|request| *request == decline));
    let declined = in_state(HookState::Declined, claude);
    window.receive(Event::AgentHooksChanged(vec![declined]));
    assert!(!window.is_on_screen("notice-strip"));
}

#[gpui::test]
fn nothing_is_asked_before_the_agent_runs_or_when_agents_are_not_resumed(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let waiting = AgentHook {
        has_run: false,
        ..hook("pi", "Pi")
    };
    window.receive(Event::AgentHooksChanged(vec![waiting]));
    assert!(!window.is_on_screen("notice-strip"));

    let mut settings = Settings::default();
    settings.general.resume_agents = false;
    window.receive(Event::SettingsChanged(settings.into()));
    window.receive(Event::AgentHooksChanged(vec![hook("pi", "Pi")]));
    assert!(!window.is_on_screen("notice-strip"));
}
