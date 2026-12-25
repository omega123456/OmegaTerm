use std::sync::Arc;

use gpui::TestAppContext;
use omegaterm_app::alerts::sound::Tune;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::notices::NoticeKind;
use omegaterm_engine::contract::settings::{AlertSettings, AlertSound, Settings};

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::notice_event;
use crate::support::window_tester::WindowTester;

const EVERY_KIND: [NoticeKind; 4] = [
    NoticeKind::NeedsYou,
    NoticeKind::Done,
    NoticeKind::Failed,
    NoticeKind::MayBeWaiting,
];

fn tunes_with(sound: AlertSound, cx: &mut TestAppContext) -> Vec<Tune> {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let hidden_pane = window.focused_pane();
    window.change(|application, cx| application.open_default_tab(cx));
    window.receive(Event::SettingsChanged(Arc::new(Settings {
        alerts: AlertSettings {
            sound,
            ..AlertSettings::default()
        },
        ..Settings::default()
    })));
    for kind in EVERY_KIND {
        window.receive(notice_event(hidden_pane, kind));
    }
    window.system.tunes()
}

#[gpui::test]
fn no_sound_plays_by_default(cx: &mut TestAppContext) {
    assert_eq!(tunes_with(AlertSound::default(), cx), []);
}

#[gpui::test]
fn one_choice_plays_only_for_agents_that_need_the_person(cx: &mut TestAppContext) {
    assert_eq!(tunes_with(AlertSound::NeedsYou, cx), [Tune::NeedsYou]);
}

#[gpui::test]
fn another_choice_plays_for_every_alert(cx: &mut TestAppContext) {
    let every_tune = [Tune::NeedsYou, Tune::Done, Tune::Failed];
    assert_eq!(tunes_with(AlertSound::All, cx), every_tune);
}
