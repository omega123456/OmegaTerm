use gpui::TestAppContext;
use omegaterm_app::{application, main_window};

use crate::support::sample_application::SampleSetup;

#[gpui::test]
async fn the_window_opens(cx: &mut TestAppContext) {
    cx.update(application::prepare);
    let sample = cx.update(|cx| SampleSetup::default().open(cx));

    let window = cx
        .update(|cx| main_window::open(&sample.application, cx))
        .await
        .unwrap();
    cx.run_until_parked();

    assert_eq!(cx.windows().len(), 1);
    assert!(window.update(cx, |_, _, _| ()).is_ok());
}
