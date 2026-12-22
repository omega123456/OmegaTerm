use alacritty_terminal::term::TermMode;
use omegaterm_engine::contract::input::{Modifiers, MouseAction, MouseButton, MouseInput};
use omegaterm_engine::contract::snapshot::{GridPoint, TextArea};
use omegaterm_engine::terminal::mouse::encode;

const LONG_CLICKS: TermMode = TermMode::MOUSE_REPORT_CLICK.union(TermMode::SGR_MOUSE);
const LONG_DRAGS: TermMode = TermMode::MOUSE_DRAG.union(TermMode::SGR_MOUSE);
const LONG_MOVES: TermMode = TermMode::MOUSE_MOTION.union(TermMode::SGR_MOUSE);

fn input(action: MouseAction, column: usize) -> MouseInput {
    MouseInput {
        action,
        point: GridPoint {
            area: TextArea::Output,
            visible_row: 4,
            column,
        },
        modifiers: Modifiers::default(),
    }
}

fn encoded(action: MouseAction, modes: TermMode) -> Option<String> {
    encode(input(action, 9), modes).map(|bytes| String::from_utf8(bytes).unwrap())
}

#[test]
fn clicks_are_reported_in_the_long_form() {
    let press = MouseAction::Press(MouseButton::Left);
    let release = MouseAction::Release(MouseButton::Right);
    assert_eq!(encoded(press, LONG_CLICKS).unwrap(), "\x1b[<0;10;5M");
    assert_eq!(encoded(release, LONG_CLICKS).unwrap(), "\x1b[<2;10;5m");
    assert_eq!(
        encoded(MouseAction::ScrollUp, LONG_CLICKS).unwrap(),
        "\x1b[<64;10;5M"
    );
    assert_eq!(
        encoded(MouseAction::ScrollDown, LONG_CLICKS).unwrap(),
        "\x1b[<65;10;5M"
    );
}

#[test]
fn only_wanted_movements_are_reported() {
    let drag = MouseAction::Drag(MouseButton::Middle);
    assert_eq!(encoded(drag, LONG_CLICKS), None);
    assert_eq!(encoded(drag, LONG_DRAGS).unwrap(), "\x1b[<33;10;5M");
    assert_eq!(encoded(MouseAction::Move, LONG_DRAGS), None);
    assert_eq!(
        encoded(MouseAction::Move, LONG_MOVES).unwrap(),
        "\x1b[<35;10;5M"
    );
    assert_eq!(encoded(MouseAction::ScrollUp, TermMode::empty()), None);
}

#[test]
fn modifiers_are_added_to_the_button() {
    let mut click = input(MouseAction::Press(MouseButton::Left), 0);
    click.modifiers = Modifiers {
        control: true,
        alt: true,
        shift: true,
        command: false,
    };
    assert_eq!(encode(click, LONG_CLICKS).unwrap(), b"\x1b[<28;1;5M");
}

#[test]
fn the_short_form_leaves_out_places_it_cannot_express() {
    let press = MouseAction::Press(MouseButton::Left);
    let release = MouseAction::Release(MouseButton::Left);
    let clicks = TermMode::MOUSE_REPORT_CLICK;
    assert_eq!(encode(input(press, 9), clicks).unwrap(), b"\x1b[M \x2a\x25");
    assert_eq!(
        encode(input(release, 9), clicks).unwrap(),
        b"\x1b[M#\x2a\x25"
    );
    assert_eq!(encode(input(press, 300), clicks), None);

    let long_places = clicks | TermMode::UTF8_MOUSE;
    let expected = "\x1b[M \u{14d}\x25";
    assert_eq!(
        encode(input(press, 300), long_places).unwrap(),
        expected.as_bytes()
    );
    assert_eq!(encode(input(press, 3000), long_places), None);
}
