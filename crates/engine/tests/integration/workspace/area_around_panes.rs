use omegaterm_engine::workspace::areas::Area;

#[test]
fn the_area_around_panes_holds_all_of_them() {
    let top_left = Area {
        left: 0.0,
        top: 0.0,
        width: 0.25,
        height: 0.5,
    };
    let bottom_right = Area {
        left: 0.5,
        top: 0.5,
        width: 0.5,
        height: 0.5,
    };

    assert_eq!(
        Area::around([bottom_right, top_left]),
        Some(Area {
            left: 0.0,
            top: 0.0,
            width: 1.0,
            height: 1.0,
        })
    );
}

#[test]
fn there_is_no_area_around_nothing() {
    assert_eq!(Area::around([]), None);
}
