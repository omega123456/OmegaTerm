use std::time::Duration;

use omegaterm_app::window::elapsed::elapsed_text;

#[test]
fn times_are_short() {
    assert_eq!(elapsed_text(Duration::from_secs(47)), "47s");
    assert_eq!(elapsed_text(Duration::from_secs(107)), "1m 47s");
    assert_eq!(elapsed_text(Duration::from_secs(3720)), "1h 2m");
}
