mod group_menu;
mod menu_parts;
mod new_tab_menu;
mod pane_menu;
mod tab_menu;

use gpui::{
    AnyElement, App, Context, DismissEvent, Entity, Focusable as _, IntoElement as _,
    ParentElement as _, Pixels, Point, Subscription, Window, anchored, deferred, div, px,
};
use gpui_component::menu::{PopupMenu, PopupMenuItem};

use crate::application::events::{MenuKind, WantedMenu};
use crate::application::state::Application;

use menu_parts::MenuParts;
pub use menu_parts::bind_choice_keys;

const MENU_WIDTH: f32 = 288.0;
const MENU_MARGIN: f32 = 8.0;
const MENU_LAYER: usize = 2;

pub struct OpenMenu {
    menu: Entity<PopupMenu>,
    position: Point<Pixels>,
    _dismissed: Subscription,
}

impl OpenMenu {
    pub fn open<View: 'static>(
        wanted: WantedMenu,
        application: &Entity<Application>,
        opening: MenuOpening<'_, '_, View>,
    ) -> Self {
        let MenuOpening {
            window,
            cx,
            on_dismissed,
        } = opening;
        let items = items_of(
            wanted.kind,
            &MenuParts {
                application,
                state: application.read(cx),
            },
        );
        let menu = PopupMenu::build(window, cx, |menu, _, _| {
            let menu = menu
                .min_w(px(MENU_WIDTH))
                .max_w(px(MENU_WIDTH))
                .accessibility_label(name_of(wanted.kind));
            items.into_iter().fold(menu, PopupMenu::item)
        });
        let dismissed = cx.subscribe_in(
            &menu,
            window,
            move |view, _, _: &DismissEvent, window, cx| {
                on_dismissed(view, window, cx);
            },
        );
        window.focus(&menu.focus_handle(cx), cx);
        Self {
            menu,
            position: wanted.position,
            _dismissed: dismissed,
        }
    }

    pub fn has_keyboard(&self, window: &Window, cx: &App) -> bool {
        self.menu.focus_handle(cx).contains_focused(window, cx)
    }

    pub fn drawn(&self) -> AnyElement {
        deferred(
            anchored()
                .position(self.position)
                .snap_to_window_with_margin(px(MENU_MARGIN))
                .child(div().child(self.menu.clone())),
        )
        .with_priority(MENU_LAYER)
        .into_any_element()
    }
}

pub struct MenuOpening<'opening, 'context, View> {
    pub window: &'opening mut Window,
    pub cx: &'opening mut Context<'context, View>,
    pub on_dismissed: fn(&mut View, &mut Window, &mut Context<View>),
}

fn items_of(kind: MenuKind, parts: &MenuParts<'_>) -> Vec<PopupMenuItem> {
    match kind {
        MenuKind::NewTab => new_tab_menu::items(parts),
        MenuKind::Tab(tab) => tab_menu::items(tab, parts),
        MenuKind::Group(group) => group_menu::items(group, parts),
        MenuKind::Pane(pane) => pane_menu::items(pane, parts),
    }
}

const fn name_of(kind: MenuKind) -> &'static str {
    match kind {
        MenuKind::NewTab => "New tab",
        MenuKind::Tab(_) => "Tab",
        MenuKind::Group(_) => "Group",
        MenuKind::Pane(_) => "Pane",
    }
}
