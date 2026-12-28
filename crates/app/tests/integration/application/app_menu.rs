use gpui::MenuItem;
use omegaterm_app::application::app_menu;

fn names_in(menu: &gpui::Menu) -> Vec<String> {
    menu.items
        .iter()
        .filter_map(|item| match item {
            MenuItem::Action { name, .. } => Some(name.to_string()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_app_menu_offers_the_usual_commands() {
    let menus = app_menu::menus();

    assert_eq!(menus[0].name, "omegaTerm");
    assert_eq!(
        names_in(&menus[0]),
        [
            "Settings",
            "Hide omegaTerm",
            "Hide Others",
            "Show All",
            "Quit omegaTerm"
        ]
    );
}

#[test]
fn the_view_menu_starts_with_the_command_palette() {
    let menus = app_menu::menus();
    let view = menus.iter().find(|menu| menu.name == "View").unwrap();

    assert_eq!(names_in(view)[0], "Command palette");
}

#[cfg(target_os = "macos")]
#[gpui::test]
fn quitting_from_the_menu_ends_the_app_when_nothing_runs(cx: &mut gpui::TestAppContext) {
    use omegaterm_engine::contract::requests::Request;

    use crate::support::sample_application::SampleSetup;

    let sample = cx.update(|cx| SampleSetup::default().open(cx));
    cx.update(|cx| {
        app_menu::install(sample.application.downgrade(), cx);
        cx.dispatch_action(&app_menu::Quit);
    });

    assert!(sample.requests.all().contains(&Request::StopAllPanes));
}
