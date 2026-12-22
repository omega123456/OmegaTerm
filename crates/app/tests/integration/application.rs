use gpui::TestAppContext;
use omegaterm_app::application;

#[gpui::test]
async fn the_window_opens(cx: &mut TestAppContext) {
    cx.update(application::prepare);

    let window = cx.update(application::open_window).await.unwrap();
    cx.run_until_parked();

    assert_eq!(cx.windows().len(), 1);
    assert!(window.update(cx, |_, _, _| ()).is_ok());
}
