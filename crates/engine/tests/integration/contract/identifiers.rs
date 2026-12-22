use omegaterm_engine::contract::identifiers::{GroupId, PaneId, TabId};

#[test]
fn unique_identifiers_never_repeat() {
    assert_ne!(PaneId::unique(), PaneId::unique());
    assert_ne!(TabId::unique(), TabId::unique());
    assert_ne!(GroupId::unique(), GroupId::unique());
}

#[test]
fn an_identifier_survives_the_trip_through_its_number() {
    let pane = PaneId::unique();

    assert_eq!(PaneId::from_number(pane.number()), pane);
    assert_eq!(PaneId::from_number(7).to_string(), "7");
}
