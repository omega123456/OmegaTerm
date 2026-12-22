use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::notices::NoticeKind;

#[test]
fn only_four_statuses_are_worth_a_notice() {
    let kinds: Vec<Option<NoticeKind>> = AgentStatus::ALL
        .iter()
        .map(|status| NoticeKind::for_status(*status))
        .collect();

    assert_eq!(
        kinds,
        [
            Some(NoticeKind::NeedsYou),
            Some(NoticeKind::Failed),
            Some(NoticeKind::Done),
            Some(NoticeKind::MayBeWaiting),
            None,
            None,
            None
        ]
    );
}

#[test]
fn may_be_waiting_never_asks_for_attention() {
    assert!(NoticeKind::NeedsYou.asks_for_attention());
    assert!(NoticeKind::Failed.asks_for_attention());
    assert!(NoticeKind::Done.asks_for_attention());
    assert!(!NoticeKind::MayBeWaiting.asks_for_attention());
}
