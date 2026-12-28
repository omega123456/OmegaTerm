mod group_menu;
mod menu_parts;
mod new_tab_menu;
mod pane_menu;
mod tab_menu;
mod worktree_items;

use gpui::{
    AnyElement, App, Context, DismissEvent, Entity, Focusable as _, IntoElement as _,
    ParentElement as _, Pixels, Point, Size, Styled as _, Subscription, Window, anchored, deferred,
    div, px, size,
};
use gpui_component::menu::{PopupMenu, PopupMenuItem};

use crate::app_zoom::{drawn_length, sized};
use crate::appearance::WindowColours;
use crate::application::events::{MenuKind, WantedMenu};
use crate::application::state::Application;

use super::floating::floating_shadow_and_edge;
use super::in_window::InWindow;

use menu_parts::MenuParts;
pub use menu_parts::bind_choice_keys;

const MENU_WIDTH: f32 = 288.0;
const PADDING_AROUND_A_LINE: f32 = 24.0;
const MENU_MARGIN: f32 = 8.0;
const BOTH_SIDES: f32 = 2.0;
const CORNER: f32 = 6.0;
const MENU_LAYER: usize = 2;
const WIDEST_SHELL_MENU: f32 = 560.0;

pub struct OpenMenu {
    menu: Entity<PopupMenu>,
    position: Point<Pixels>,
    colours: WindowColours,
    dismissed: Option<Subscription>,
}

impl OpenMenu {
    pub fn new<View: 'static>(
        wanted: WantedMenu,
        application: &Entity<Application>,
        place: &mut InWindow<'_, '_, View>,
    ) -> Self {
        let widest = widest_menu(wanted.kind, place.window);
        let items = items_of(
            wanted.kind,
            &MenuParts {
                application,
                state: application.read(place.cx),
                widest_line: widest - drawn_length(PADDING_AROUND_A_LINE, place.window),
            },
        );
        let narrowest = usual_menu_width(place.window);
        let room = room_for_menus(place.window);
        let menu = PopupMenu::build(place.window, place.cx, |menu, _, _| {
            let menu = menu
                .min_w(narrowest)
                .max_w(widest)
                .max_h(room.height)
                .scrollable(true)
                .accessibility_label(name_of(wanted.kind));
            items.into_iter().fold(menu, PopupMenu::item)
        });
        let focus = menu.focus_handle(place.cx);
        place.window.focus(&focus, place.cx);
        Self {
            menu,
            position: wanted.position,
            colours: *application.read(place.cx).appearance().colours(),
            dismissed: None,
        }
    }

    pub fn when_dismissed<View: 'static>(
        &mut self,
        on_dismissed: fn(&mut View, &mut Window, &mut Context<View>),
        place: &mut InWindow<'_, '_, View>,
    ) {
        let dismissed = place.cx.subscribe_in(
            &self.menu,
            place.window,
            move |view, _, _: &DismissEvent, window, cx| on_dismissed(view, window, cx),
        );
        self.dismissed = Some(dismissed);
    }

    pub fn has_keyboard(&self, window: &Window, cx: &App) -> bool {
        self.menu.focus_handle(cx).contains_focused(window, cx)
    }

    pub fn drawn(&self) -> AnyElement {
        deferred(
            anchored()
                .position(self.position)
                .snap_to_window_with_margin(px(MENU_MARGIN))
                .child(
                    div()
                        .rounded(sized(CORNER))
                        .shadow(floating_shadow_and_edge(&self.colours))
                        .child(self.menu.clone()),
                ),
        )
        .with_priority(MENU_LAYER)
        .into_any_element()
    }
}

fn items_of(kind: MenuKind, parts: &MenuParts<'_>) -> Vec<PopupMenuItem> {
    match kind {
        MenuKind::NewTab => new_tab_menu::items(parts),
        MenuKind::Tab(tab) => tab_menu::items(tab, parts),
        MenuKind::Group(group) => group_menu::items(group, parts),
        MenuKind::Pane(pane) => pane_menu::items(pane, parts),
    }
}

fn widest_menu(kind: MenuKind, window: &Window) -> Pixels {
    match kind {
        MenuKind::NewTab => widest_shell_menu(window),
        MenuKind::Tab(_) | MenuKind::Group(_) | MenuKind::Pane(_) => usual_menu_width(window),
    }
}

fn widest_shell_menu(window: &Window) -> Pixels {
    drawn_length(WIDEST_SHELL_MENU, window).min(room_for_menus(window).width)
}

fn usual_menu_width(window: &Window) -> Pixels {
    drawn_length(MENU_WIDTH, window).min(room_for_menus(window).width)
}

fn room_for_menus(window: &Window) -> Size<Pixels> {
    let margins = px(MENU_MARGIN * BOTH_SIDES);
    window.viewport_size() - size(margins, margins)
}

const fn name_of(kind: MenuKind) -> &'static str {
    match kind {
        MenuKind::NewTab => "New tab",
        MenuKind::Tab(_) => "Tab",
        MenuKind::Group(_) => "Group",
        MenuKind::Pane(_) => "Pane",
    }
}
