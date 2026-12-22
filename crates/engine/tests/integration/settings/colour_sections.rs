use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::settings::colour_sections::ColourSection;

#[test]
fn the_sections_hold_every_colour_once() {
    let counts = ColourSection::ALL.map(|section| section.all_roles().len());

    assert_eq!(counts, [37, 20, 7]);
    assert_eq!(counts.iter().sum::<usize>(), ColourRole::ALL.len());
}

#[test]
fn common_colours_belong_to_their_section() {
    for section in ColourSection::ALL {
        let all_roles = section.all_roles();
        assert!(
            section
                .common_roles()
                .iter()
                .all(|role| all_roles.contains(role)),
            "{}",
            section.label()
        );
    }
}

#[test]
fn colours_have_the_labels_of_the_look_page() {
    assert_eq!(ColourRole::FishColorValidPath.label(), "Valid path");
    assert_eq!(
        ColourRole::FishPagerColorSelectedPrefix.label(),
        "List selected prefix"
    );
    assert_eq!(ColourRole::BrightBlack.label(), "Bright black");
    assert_eq!(ColourSection::TabBar.label(), "Tab bar");
}

#[test]
fn only_tab_bar_colours_belong_to_the_whole_window() {
    assert!(ColourRole::Accent.belongs_to_whole_window());
    assert!(!ColourRole::FishColorCommand.belongs_to_whole_window());
    assert!(!ColourRole::Background.belongs_to_whole_window());
}
