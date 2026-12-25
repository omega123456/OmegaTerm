use std::fs;

use omegaterm_engine::contract::layout::Layout;
use omegaterm_engine::contract::problems::Problem;
use omegaterm_engine::contract::stored_layouts::{LayoutsRequest, NamedLayout, SavedLayout};

use super::support::{
    Home, file_count, has_an_agent, id, layout_called, layout_with_an_agent, save,
};

const MANY: usize = 30;

fn names(layouts: &[SavedLayout]) -> Vec<&str> {
    layouts.iter().map(|layout| layout.name.as_str()).collect()
}

#[test]
fn a_new_home_has_no_layouts() {
    assert!(Home::new().open().layouts().is_empty());
}

#[test]
fn a_saved_layout_comes_back_after_a_restart() {
    let home = Home::new();
    let first = home.open().started();
    first.layouts_after(save("review"));
    drop(first);

    let layouts = home.open().layouts();

    assert_eq!(names(&layouts), ["review"]);
    assert!(
        layouts[0]
            .layout
            .has_same_content_as(&layout_called("review"))
    );
}

#[test]
fn layouts_are_never_removed_by_themselves() {
    let home = Home::new();
    let open = home.open().started();
    for number in 0..MANY {
        open.layouts_after(save(&format!("layout {number}")));
    }

    assert_eq!(file_count(&home.folders.saved_layouts()), MANY);
    drop(open);
    assert_eq!(home.open().layouts().len(), MANY);
}

#[test]
fn the_last_used_layout_comes_first() {
    let home = Home::new();
    let open = home.open().started();
    for name in ["one", "two", "three"] {
        open.layouts_after(save(name));
        home.wait(1);
    }

    let layouts = open.layouts_after(LayoutsRequest::MarkUsed(id("one")));

    assert_eq!(names(&layouts), ["one", "three", "two"]);
}

#[test]
fn saving_under_the_same_identifier_replaces_the_layout() {
    let home = Home::new();
    let open = home.open().started();
    open.layouts_after(save("review"));

    let layouts = open.layouts_after(LayoutsRequest::Save(NamedLayout {
        id: id("review"),
        name: "Review".into(),
        layout: layout_called("other"),
    }));

    assert_eq!(names(&layouts), ["Review"]);
    assert!(
        layouts[0]
            .layout
            .has_same_content_as(&layout_called("other"))
    );
}

#[test]
fn a_renamed_layout_keeps_its_file_and_its_place() {
    let home = Home::new();
    let open = home.open().started();
    open.layouts_after(save("one"));
    home.wait(1);
    open.layouts_after(save("two"));

    let layouts = open.layouts_after(LayoutsRequest::Rename {
        id: id("one"),
        name: "Größe \"A\"".into(),
    });

    assert_eq!(names(&layouts), ["two", "Größe \"A\""]);
    assert!(home.folders.saved_layouts().join("one.toml").is_file());
}

#[test]
fn a_deleted_layout_is_gone_for_good() {
    let home = Home::new();
    let open = home.open().started();
    open.layouts_after(save("review"));

    assert!(
        open.layouts_after(LayoutsRequest::Delete(id("review")))
            .is_empty()
    );
    assert_eq!(file_count(&home.folders.saved_layouts()), 0);
}

#[test]
fn changing_a_layout_that_is_gone_does_nothing() {
    let home = Home::new();
    let open = home.open().started();

    for request in [
        LayoutsRequest::MarkUsed(id("gone")),
        LayoutsRequest::Delete(id("gone")),
    ] {
        assert!(open.layouts_after(request).is_empty());
    }
}

#[test]
fn a_saved_layout_does_not_say_what_it_was_loaded_from() {
    let home = Home::new();
    let open = home.open().started();
    let layouts = open.layouts_after(LayoutsRequest::Save(NamedLayout {
        id: id("copy"),
        name: "copy".into(),
        layout: Layout {
            loaded_from: Some(id("original")),
            ..layout_called("copy")
        },
    }));

    assert_eq!(layouts[0].layout.loaded_from, None);
}

#[test]
fn a_damaged_file_is_kept_aside_and_the_others_still_open() {
    let home = Home::new();
    let first = home.open().started();
    first.layouts_after(save("good"));
    drop(first);
    let folder = home.folders.saved_layouts();
    fs::write(folder.join("bad.toml"), "name = 5").unwrap();
    fs::write(folder.join("notes.txt"), "not a layout").unwrap();

    let open = home.open();

    let kept_as = folder.join("bad.damaged");
    assert_eq!(
        open.problem(),
        Problem::DamagedStoredLayoutKept {
            kept_as: kept_as.clone()
        }
    );
    assert_eq!(names(&open.layouts()), ["good"]);
    assert_eq!(fs::read_to_string(kept_as).unwrap(), "name = 5");
}

#[test]
fn a_layout_that_cannot_be_written_is_reported_and_not_listed() {
    let home = Home::new();
    let open = home.open().started();
    fs::remove_dir_all(home.folders.root()).unwrap();

    open.store.change_layouts(save("review"));

    assert!(matches!(
        open.problem(),
        Problem::SavedLayoutNotChanged { .. }
    ));
    assert!(open.layouts().is_empty());
}

#[test]
fn a_saved_layout_holds_no_agents() {
    let home = Home::new();
    let open = home.open().started();

    let layouts = open.layouts_after(LayoutsRequest::Save(NamedLayout {
        id: id("review"),
        name: "review".into(),
        layout: layout_with_an_agent(),
    }));

    assert!(!has_an_agent(&layouts[0].layout));
}
