use gpui::TestAppContext;
use omegaterm_engine::contract::agent_hooks::{AgentHook, AgentHookRequest, HookState};
use omegaterm_engine::contract::agents::AgentId;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::problems::Problem;
use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::requests::Request;

use super::panel_tester::PanelTester;

fn hook(name: &str, state: HookState) -> AgentHook {
    AgentHook {
        agent: AgentId(name.to_lowercase()),
        name: name.into(),
        state,
        asks_for_approval: name == "Codex",
        has_run: false,
        problem: None,
    }
}

#[gpui::test]
fn hooks_are_added_and_removed_on_the_general_page(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::General, cx);
    assert!(
        window
            .accessible("List", "Agents on this computer")
            .is_none()
    );

    window.receive(Event::AgentHooksChanged(vec![
        hook("Claude", HookState::NotNeeded),
        hook("Codex", HookState::NotAnswered),
        hook("Pi", HookState::Added),
        hook("Other", HookState::NotOffered),
    ]));

    let rows = [
        "Claude. Needs no hook",
        "Codex. Codex may ask you to approve the hook",
        "Pi",
        "Other. Can't tell its conversation, so it starts a new one",
    ];
    for row in rows {
        assert!(window.accessible("ListItem", row).is_some(), "{row}");
    }
    window.use_control("Add hook: Codex", "enter");
    window.use_control("Remove hook: Pi", "space");
    for request in [
        AgentHookRequest::Add(AgentId("codex".into())),
        AgentHookRequest::Remove(AgentId("pi".into())),
    ] {
        let wanted = Request::AgentHooks(request);
        assert!(window.has_sent(|sent| *sent == wanted));
    }
}

#[gpui::test]
fn a_hook_that_could_not_be_added_shows_the_reason(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::General, cx);
    let reason = "hooks.json has a mistake in it";
    let failed = AgentHook {
        problem: Some(reason.into()),
        ..hook("Pi", HookState::NotAnswered)
    };

    window.receive(Event::AgentHooksChanged(vec![failed]));
    window.receive(Event::ProblemFound(Problem::AgentHookNotChanged {
        reason: reason.into(),
    }));

    let row = format!("Pi. {reason}");
    assert!(window.accessible("ListItem", &row).is_some());
}
