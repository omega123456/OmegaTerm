use gpui::{App, Context, Entity, Hsla, Pixels, px};
use image::{Rgba, RgbaImage};
use omegaterm_app::appearance::{WindowColours, exact_colour};
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::{Colour, ColourChanges};
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::layout::{ColourOwner, OwnColours, SplitTree};
use omegaterm_engine::contract::settings::{LookSettings, Settings, ThemeName};

use crate::sample_events::{agent_event, branch_event, project_event};
use crate::sample_window::{SampleWindow, six_panes, two_panes};
use crate::support::{Screen, USUAL_SCALE_FACTOR, assert_matches_accepted, bring_to_the_front};

const FIFTH: usize = 4;
const HALF: f64 = 0.5;
const NARROW_SHARE: f64 = 0.25;
const HEADERS_TOP: f32 = 40.0;
const HEADERS_BOTTOM: f32 = 72.0;
const MIDDLE_OF_THE_HEADERS: f32 = 56.0;
const INSIDE_THE_MARK: u32 = 1;
const BESIDE_THE_MARK: u32 = 6;
const SUBTAB_MARK_COLUMN: f32 = 25.0;
const FIRST_SUBTAB_CENTER: f32 = 208.0;
const SECOND_SUBTAB_CENTER: f32 = 236.0;
const OWN_TEXT_COLOUR: Colour = Colour::from_hex(0xF0_60_A0);

struct PanesPicture {
    screen: Screen,
    application: Entity<Application>,
    panes: Vec<PaneId>,
}

#[derive(Debug, PartialEq, Eq)]
struct Spot {
    column: u32,
    row: u32,
}

impl PanesPicture {
    fn new(shown_panes: SplitTree) -> Self {
        Self::with_theme(shown_panes, ThemeName::DARK_SYSTEM)
    }

    fn with_theme(shown_panes: SplitTree, theme: ThemeName) -> Self {
        let settings = Settings {
            look: LookSettings {
                theme,
                ..LookSettings::default()
            },
            ..Settings::default()
        };
        let sample = SampleWindow {
            settings,
            shown_panes,
        };
        let mut screen = Screen::new();
        let application = screen.update(|cx| sample.open(cx));
        let panes = screen.update(|cx| application.read(cx).workspace().visible_panes());
        Self {
            screen,
            application,
            panes,
        }
    }

    fn change(&mut self, change: impl FnOnce(&mut Application, &mut Context<Application>)) {
        self.screen.update(|cx| self.application.update(cx, change));
    }

    fn work_in(&mut self, position: usize) {
        let pane = self.panes[position];
        let events = [
            agent_event(pane, AgentStatus::Working),
            project_event(pane, "shop"),
            branch_event(pane, "checkout"),
        ];
        self.change(|application, cx| application.receive_all(events.into(), cx));
        self.focus(position);
    }

    fn zoom(&mut self, position: usize) {
        let pane = self.panes[position];
        self.change(|application, cx| {
            application.change_with(|workspace| workspace.with_zoom_switched(pane), cx);
        });
    }

    fn focus(&mut self, position: usize) {
        let pane = self.panes[position];
        self.change(|application, cx| application.focus_pane(pane, cx));
    }

    fn use_own_text_colour(&mut self) {
        self.change(|application, cx| {
            let tab = application.workspace().active_tab().unwrap().id;
            let own_colours = OwnColours {
                owner: ColourOwner::Tab(tab),
                colours: ColourChanges::from([(ColourRole::Foreground, OWN_TEXT_COLOUR)]),
            };
            application.receive(Event::OwnColoursRestored(own_colours), cx);
        });
    }

    fn colours_of_the_shown_tab(&mut self) -> WindowColours {
        self.screen.update(|cx| {
            let application = self.application.read(cx);
            let tab = application.workspace().active_tab().unwrap().id;
            let palette = application.palette_of_tab(tab);
            application.appearance().colours_for(&palette)
        })
    }

    fn take(&mut self, after_opening: impl FnOnce(&mut App)) -> RgbaImage {
        self.screen
            .show_main_window(&self.application, after_opening)
    }

    fn first_column_of_the_panes(&mut self) -> u32 {
        let width = self.screen.update(|cx| {
            let application = self.application.read(cx);
            application.workspace().layout().tab_bar.width
        });
        device_pixels(Pixels::from(width).as_f32())
    }
}

fn device_pixels(length: f32) -> u32 {
    let pixels = px((length * USUAL_SCALE_FACTOR).round());
    u32::try_from(usize::from(pixels)).unwrap()
}

fn pixel_of(colour: Hsla) -> Rgba<u8> {
    let Colour { red, green, blue } = exact_colour(colour);
    Rgba([red, green, blue, u8::MAX])
}

fn different_spots(before: &RgbaImage, after: &RgbaImage) -> Vec<Spot> {
    before
        .enumerate_pixels()
        .filter(|(column, row, pixel)| after.get_pixel(*column, *row) != *pixel)
        .map(|(column, row, _)| Spot { column, row })
        .collect()
}

#[test]
fn the_fifth_of_six_panes_is_active() {
    let mut picture = PanesPicture::new(six_panes());
    picture.work_in(FIFTH);

    let screenshot = picture.take(bring_to_the_front);

    assert_matches_accepted("active_pane_of_six", &screenshot);
}

#[test]
fn the_fifth_of_six_panes_is_active_in_a_light_theme() {
    let mut picture = PanesPicture::with_theme(six_panes(), ThemeName::LIGHT_SYSTEM);
    picture.work_in(FIFTH);

    let screenshot = picture.take(bring_to_the_front);

    assert_matches_accepted("active_pane_of_six_light", &screenshot);
}

#[test]
fn the_mark_is_grey_while_the_window_is_in_the_background() {
    let mut picture = PanesPicture::new(six_panes());
    picture.work_in(FIFTH);

    let screenshot = picture.take(|_| {});

    assert_matches_accepted("active_pane_in_background", &screenshot);
}

#[test]
fn a_narrow_active_pane_keeps_its_mark_without_buttons() {
    let mut picture = PanesPicture::new(two_panes(NARROW_SHARE));
    picture.work_in(0);

    let screenshot = picture.take(bring_to_the_front);

    assert_matches_accepted("active_pane_narrow", &screenshot);
}

#[test]
fn a_zoomed_active_pane_keeps_its_mark() {
    let mut picture = PanesPicture::new(six_panes());
    picture.work_in(FIFTH);
    picture.zoom(FIFTH);

    let screenshot = picture.take(bring_to_the_front);

    assert_matches_accepted("active_pane_zoomed", &screenshot);
}

#[test]
fn the_lifted_header_uses_the_colours_of_its_own_tab() {
    let mut picture = PanesPicture::new(two_panes(HALF));
    picture.focus(0);
    let usual = picture.colours_of_the_shown_tab();
    picture.use_own_text_colour();
    let own = picture.colours_of_the_shown_tab();
    assert_ne!(own.raised, usual.raised);
    let edge = picture.first_column_of_the_panes();
    let row = device_pixels(MIDDLE_OF_THE_HEADERS);

    let screenshot = picture.take(bring_to_the_front);

    let colour_at = |column| *screenshot.get_pixel(column, row);
    assert_eq!(colour_at(edge + INSIDE_THE_MARK), pixel_of(own.accent));
    assert_eq!(colour_at(edge + BESIDE_THE_MARK), pixel_of(own.raised));
}

#[test]
fn the_sidebar_mark_moves_to_the_focused_pane() {
    let mut picture = PanesPicture::new(two_panes(HALF));
    let accent = pixel_of(picture.colours_of_the_shown_tab().accent);
    let column = device_pixels(SUBTAB_MARK_COLUMN);
    let first_row = device_pixels(FIRST_SUBTAB_CENTER);
    let second_row = device_pixels(SECOND_SUBTAB_CENTER);

    picture.focus(0);
    let first_active = picture.take(|_| {});
    assert_eq!(first_active.get_pixel(column, first_row), &accent);
    assert_ne!(first_active.get_pixel(column, second_row), &accent);

    picture.focus(1);
    let second_active = picture.take(|_| {});
    assert_ne!(second_active.get_pixel(column, first_row), &accent);
    assert_eq!(second_active.get_pixel(column, second_row), &accent);
}

#[test]
fn a_change_of_focus_paints_nothing_over_the_terminals() {
    let mut picture = PanesPicture::new(two_panes(HALF));
    picture.focus(0);
    let with_first_active = picture.take(|_| {});
    picture.focus(1);
    let with_second_active = picture.take(|_| {});
    let first_column = picture.first_column_of_the_panes();
    let headers = device_pixels(HEADERS_TOP)..device_pixels(HEADERS_BOTTOM);

    let changed: Vec<Spot> = different_spots(&with_first_active, &with_second_active)
        .into_iter()
        .filter(|spot| spot.column >= first_column)
        .collect();
    let below_the_headers = changed.iter().find(|spot| !headers.contains(&spot.row));

    assert!(!changed.is_empty());
    assert_eq!(below_the_headers, None);
}
