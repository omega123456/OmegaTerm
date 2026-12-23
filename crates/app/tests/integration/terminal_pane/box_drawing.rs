use gpui::{Bounds, Pixels, point, px, size};
use omegaterm_app::terminal_pane::box_characters::{is_drawn_directly, rectangles};
use omegaterm_app::terminal_pane::box_lines::LineCell;

const CURVES_AND_DIAGONALS: &str = "╭╮╯╰╱╲╳";

fn cell() -> LineCell {
    LineCell {
        bounds: Bounds::new(point(px(80.0), px(60.0)), size(px(8.0), px(20.0))),
        stroke: px(1.0),
        scale_factor: 2.0,
    }
}

fn whole_drawing(character: char) -> Bounds<Pixels> {
    let parts = rectangles(character, &cell()).into_iter();
    parts.reduce(|all, part| all.union(&part)).unwrap()
}

#[test]
fn lines_reach_the_neighbouring_cells() {
    let edges = cell().bounds;
    for character in "─━═┼╋╬├┴╠".chars() {
        assert_eq!(
            whole_drawing(character).right(),
            edges.right(),
            "{character}"
        );
    }
    for character in "─━═┼╋╬┤┬╣".chars() {
        assert_eq!(whole_drawing(character).left(), edges.left(), "{character}");
    }
    for character in "│┃║┼╋╬┬┐╔".chars() {
        assert_eq!(
            whole_drawing(character).bottom(),
            edges.bottom(),
            "{character}"
        );
    }
    for character in "│┃║┼╋╬┴└╝".chars() {
        assert_eq!(whole_drawing(character).top(), edges.top(), "{character}");
    }
}

#[test]
fn every_box_and_block_character_stays_in_its_cell() {
    let edges = cell().bounds;
    let straight = ('\u{2500}'..='\u{259f}').filter(|&it| !CURVES_AND_DIAGONALS.contains(it));
    for character in straight {
        let drawing = whole_drawing(character);
        assert!(is_drawn_directly(character));
        assert!(!drawing.is_empty(), "{character}");
        assert_eq!(drawing.intersect(&edges), drawing, "{character}");
    }
}

#[test]
fn halves_of_a_block_fill_the_cell_together() {
    let edges = cell().bounds;

    assert_eq!(whole_drawing('▀').union(&whole_drawing('▄')), edges);
    assert_eq!(whole_drawing('▌').union(&whole_drawing('▐')), edges);
    assert_eq!(whole_drawing('▀').bottom(), whole_drawing('▄').top());
    assert_eq!(whole_drawing('▌').right(), whole_drawing('▐').left());
}

#[test]
fn letters_are_left_to_the_font() {
    assert!(
        "aé日→▶"
            .chars()
            .all(|character| !is_drawn_directly(character))
    );
}
