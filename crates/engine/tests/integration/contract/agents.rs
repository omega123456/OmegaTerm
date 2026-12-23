use omegaterm_engine::contract::agents::{AgentStatus, PaneFacts, PaneVisibility, Percentage};
use omegaterm_engine::contract::identifiers::PaneId;

#[test]
fn statuses_are_ordered_from_most_to_least_urgent() {
    let labels: Vec<&str> = AgentStatus::ALL
        .iter()
        .map(|status| status.label())
        .collect();

    assert!(AgentStatus::ALL.is_sorted());
    assert_eq!(
        labels,
        [
            "Needs you",
            "Failed",
            "Done",
            "May be waiting",
            "Working",
            "Stopped",
            "Idle"
        ]
    );
}

#[test]
fn the_most_urgent_status_wins() {
    let statuses = [AgentStatus::Idle, AgentStatus::Failed, AgentStatus::Working];

    assert_eq!(
        AgentStatus::most_urgent(statuses),
        Some(AgentStatus::Failed)
    );
    assert_eq!(AgentStatus::most_urgent([]), None);
}

#[test]
fn a_percentage_never_exceeds_one_hundred() {
    assert_eq!(Percentage::limited(62).value(), 62);
    assert_eq!(Percentage::limited(250).value(), 100);
}

#[test]
fn a_pane_is_seen_only_on_screen_with_the_app_in_front() {
    let visibility = |is_on_screen, is_app_in_front| PaneVisibility {
        is_on_screen,
        is_app_in_front,
    };

    assert!(visibility(true, true).can_person_see_it());
    assert!(!visibility(true, false).can_person_see_it());
    assert!(!visibility(false, true).can_person_see_it());
}

#[test]
fn a_new_pane_starts_without_any_facts() {
    let facts = PaneFacts::new(PaneId::from_number(4));

    assert_eq!(facts.pane, PaneId::from_number(4));
    assert_eq!(facts.command.running_since, None);
    assert_eq!(facts.command.last_exit_status, None);
    assert_eq!(facts.screen.last_output, None);
    assert_eq!(facts.last_interrupt_key, None);
    assert_eq!(facts.last_control_c, None);
    assert_eq!(facts.processes.shell, None);
}
