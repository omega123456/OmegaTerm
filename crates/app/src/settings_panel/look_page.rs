mod colour_picker;
mod colour_place;
mod colour_rows;
mod colour_sliders;
pub(super) mod colour_swatches;
mod colour_text;
mod fish_theme;
mod fish_theme_outcome;
mod number_slider;
mod theme_cards;

use std::collections::HashMap;
use std::sync::Arc;

use gpui::{
    App, ClickEvent, Context, Entity, IntoElement, ParentElement as _, Render, ScrollAnchor,
    Styled as _, Subscription, Task, Window, div,
};
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::settings::{
    CursorShape, LookSettings, NumberLimits, SettingChange, SettingName, SettingsRequest, TabRows,
};
use omegaterm_engine::settings::colour_sections::ColourSection;

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::events::ApplicationEvent;
use crate::application::state::Application;
use crate::window::controls::{CheckboxName, checkbox, switched_off_checkbox};
use crate::window::in_window::InWindow;

use super::controls::{Choice, SegmentedLook, choices_of, heading, hint, segmented};
use super::fonts::monospace_fonts;
use super::page_view::PageParts;
use super::resetting::{Resetting, SettingTitle};
use super::select_row::{SelectContent, SelectItem, SelectRow};
use super::setting_texts::{cursor_text, tab_rows_text};
use super::typed_field::TypedField;
use colour_place::{ColourPlace, ColourScope};
use colour_rows::{ColourRows, OpenPicker};
use colour_text::{ColourText, colour_text_in_use};
use fish_theme::FishThemeWork;
use number_slider::{LookNumber, NumberSlider};
use theme_cards::theme_cards;

const PAGE_TOP: f32 = 4.0;
const APP_ZOOM_LABEL: &str = "Zoom";
const FONT_LABEL: &str = "Font";
const FOLLOW_SYSTEM: CheckboxName = CheckboxName {
    id: "follow-system",
    label: "Light by day, dark by night, with the system",
};
const PICKING_HINT: &str = "Click any word in the terminal to find its colour here.";
const LIGATURES: CheckboxName = CheckboxName {
    id: "ligatures",
    label: "Join symbols such as => and != (ligatures)",
};
const BLUR: CheckboxName = CheckboxName {
    id: "blur",
    label: "Blur what's behind the window",
};
const SOLID_HINT: &str = "Lower the opacity first. A solid background hides what's behind it.";

pub(super) struct LookPage {
    application: Entity<Application>,
    colours_shown: ColoursShown,
    picked_row: ScrollAnchor,
    colour_texts: HashMap<ColourRole, Entity<TypedField<ColourText>>>,
    open_picker: Option<OpenPicker>,
    fish_theme: FishThemeWork,
    sliders: Vec<NumberSlider>,
    fonts: Arc<[String]>,
    font: SelectRow<String>,
    app_zoom: SelectRow<u16>,
    _font_search: Task<()>,
    _subscriptions: [Subscription; 2],
}

#[derive(Clone, Copy)]
struct ColoursShown {
    scope: ColourScope,
    section: ColourSection,
    has_all_roles: bool,
    picked: Option<ColourRole>,
}

impl ColoursShown {
    const FIRST: Self = Self {
        scope: ColourScope::Everywhere,
        section: ColourSection::Fish,
        has_all_roles: false,
        picked: None,
    };

    fn after_picking(self, role: ColourRole) -> Self {
        let section = role.section();
        let is_behind_show_all = !section.common_roles().contains(&role);
        Self {
            section,
            has_all_roles: self.has_all_roles || is_behind_show_all,
            picked: Some(role),
            ..self
        }
    }

    fn roles(self) -> Vec<ColourRole> {
        if !self.has_all_roles {
            return self.section.common_roles().to_vec();
        }
        let common = self.section.common_roles();
        let mut roles = self.section.all_roles();
        roles.sort_by_key(|role| !common.contains(role));
        roles
    }
}

impl LookPage {
    pub fn new(parts: &PageParts, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let application = &parts.application;
        let subscriptions = [
            cx.observe_in(application, window, |page, _, window, cx| {
                page.follow_application(InWindow { window, cx });
            }),
            cx.subscribe_in(application, window, |page, _, event, window, cx| {
                page.receive(event, InWindow { window, cx });
            }),
        ];
        let fonts: Arc<[String]> = Arc::default();
        let font_choice = fonts_to_choose(&fonts, application.read(cx));
        let mut place = InWindow { window, cx };
        let font = SelectRow::new(font_choice, &mut place, |page, family, cx| {
            page.change(SettingChange::FontFamily(family), cx);
        });
        let zoom_choice = zooms_to_choose(application.read(place.cx));
        let app_zoom = SelectRow::new(zoom_choice, &mut place, |page, percent, cx| {
            page.change(SettingChange::AppZoom(percent), cx);
        });
        let sliders = LookNumber::ALL
            .map(|number| NumberSlider::new(number, application, &mut place))
            .into();
        let mut page = Self {
            application: application.clone(),
            colours_shown: ColoursShown::FIRST,
            picked_row: ScrollAnchor::for_handle(parts.scroll.clone()),
            colour_texts: HashMap::new(),
            open_picker: None,
            fish_theme: FishThemeWork::default(),
            sliders,
            fonts,
            font,
            app_zoom,
            _font_search: look_for_fonts(&mut place),
            _subscriptions: subscriptions,
        };
        page.follow_application(place);
        page
    }

    fn follow_application(&mut self, mut place: InWindow<'_, '_, Self>) {
        let application = self.application.clone();
        let scope = self.colours_shown.scope;
        if !scope.is_possible_in(application.read(place.cx)) {
            self.colours_shown.scope = ColourScope::Everywhere;
        }
        let fonts = fonts_to_choose(&self.fonts, application.read(place.cx));
        self.font.show(fonts, &mut place);
        let zooms = zooms_to_choose(application.read(place.cx));
        self.app_zoom.show(zooms, &mut place);
        for slider in &mut self.sliders {
            slider.follow(&application, &mut place);
        }
        self.show_current_colours(&mut place);
        place.cx.notify();
    }

    fn receive(&mut self, event: &ApplicationEvent, mut place: InWindow<'_, '_, Self>) {
        let ApplicationEvent::ColourRolePicked(role) = event else {
            return;
        };
        let shown = self.colours_shown.after_picking(*role);
        self.show_colours(shown, &mut place);
        self.picked_row.scroll_to(place.window, place.cx);
        place.window.on_next_frame(|window, _| window.refresh());
    }

    fn show_colours(&mut self, shown: ColoursShown, place: &mut InWindow<'_, '_, Self>) {
        self.colours_shown = shown;
        self.fish_theme.forget_outcome();
        self.show_current_colours(place);
        place.cx.notify();
    }

    fn shows_on_click(
        &self,
        shown: ColoursShown,
        cx: &Context<Self>,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        cx.listener(move |page, _, window, cx| {
            page.show_colours(shown, &mut InWindow { window, cx });
        })
    }

    fn show_current_colours(&mut self, place: &mut InWindow<'_, '_, Self>) {
        let application = self.application.clone();
        let shown = self.colours_shown;
        for role in shown.roles() {
            let colour = ColourPlace {
                role,
                scope: shown.scope,
            };
            let in_use = colour_text_in_use(colour, application.read(place.cx));
            let field = self
                .colour_texts
                .entry(role)
                .or_insert_with(|| TypedField::new(in_use.clone(), &application, place));
            TypedField::follow(field, in_use, place);
        }
    }

    fn change(&self, change: SettingChange, cx: &App) {
        self.application
            .read(cx)
            .change_settings(SettingsRequest::Change(change));
    }

    fn colours(&self, colours: &WindowColours, cx: &Context<Self>) -> gpui::Div {
        let shown = self.colours_shown;
        let scope_look = SegmentedLook {
            name: "Where the colour changes",
            colours,
        };
        let scopes = ColourScope::possible_in(self.application.read(cx));
        let scopes = scopes.into_iter().map(|scope| Choice {
            label: scope.label(),
            is_chosen: scope == shown.scope,
            value: scope,
        });
        let scopes = segmented(&scope_look, scopes, |scope| {
            self.shows_on_click(ColoursShown { scope, ..shown }, cx)
        });
        let section_look = SegmentedLook {
            name: "Colours of",
            colours,
        };
        let sections = ColourSection::ALL.map(|section| Choice {
            label: section.label(),
            is_chosen: section == shown.section,
            value: section,
        });
        let sections = segmented(&section_look, sections, |section| {
            self.shows_on_click(ColoursShown { section, ..shown }, cx)
        });
        let rows = ColourRows {
            page: self,
            colours: *colours,
            cx,
        };
        div()
            .child(heading("Colours"))
            .child(hint(PICKING_HINT, colours))
            .child(scopes)
            .child(sections)
            .child(rows.drawn())
            .children(self.fish_theme_controls(colours, cx))
    }

    const fn resetting<'drawing>(&'drawing self, cx: &'drawing App) -> Resetting<'drawing> {
        Resetting {
            application: &self.application,
            is_usable: true,
            cx,
        }
    }

    fn slider(&self, wanted: LookNumber, cx: &App) -> Option<gpui::Div> {
        self.sliders
            .iter()
            .find(|slider| slider.number == wanted)
            .map(|slider| slider.drawn(&self.resetting(cx)))
    }

    fn theme_settings(&self, colours: &WindowColours, cx: &Context<Self>) -> gpui::Div {
        let resetting = self.resetting(cx);
        let look = &self.application.read(cx).settings().look;
        let follow_system = checkbox(FOLLOW_SYSTEM, look.follow_system, colours).on_click(
            cx.listener(|page, is_on: &bool, _, cx| {
                page.change(SettingChange::FollowSystem(*is_on), cx);
            }),
        );
        div()
            .child(resetting.title(SettingTitle::heading(SettingName::Theme, "Theme")))
            .child(theme_cards(&self.application, colours, cx))
            .child(resetting.beside(SettingName::FollowSystem, follow_system))
    }

    fn text_settings(&self, colours: &WindowColours, cx: &Context<Self>) -> gpui::Div {
        let resetting = self.resetting(cx);
        let look = &self.application.read(cx).settings().look;
        let ligatures = checkbox(LIGATURES, look.ligatures, colours).on_click(cx.listener(
            |page, is_on: &bool, _, cx| {
                page.change(SettingChange::Ligatures(*is_on), cx);
            },
        ));
        div()
            .child(heading("Text"))
            .child(resetting.title(SettingTitle::label(SettingName::FontFamily, FONT_LABEL)))
            .child(self.font.drawn())
            .child(resetting.beside(SettingName::Ligatures, ligatures))
            .children(self.slider(LookNumber::FontSize, cx))
            .children(self.slider(LookNumber::LineHeight, cx))
            .children(self.slider(LookNumber::PanePadding, cx))
    }

    fn window_settings(&self, colours: &WindowColours, cx: &Context<Self>) -> gpui::Div {
        let look = &self.application.read(cx).settings().look;
        let is_solid = f64::from(look.opacity) >= NumberLimits::OPACITY.maximum;
        let solid_hint = is_solid.then(|| hint(SOLID_HINT, colours));
        let checkbox = match is_solid {
            true => switched_off_checkbox(BLUR, look.blur),
            false => checkbox(BLUR, look.blur, colours),
        };
        let blur = checkbox.on_click(cx.listener(|page, is_on: &bool, _, cx| {
            page.change(SettingChange::Blur(*is_on), cx);
        }));
        div()
            .child(heading("Window"))
            .children(self.slider(LookNumber::Opacity, cx))
            .child(self.resetting(cx).beside(SettingName::Blur, blur))
            .children(solid_hint)
    }

    fn cursor_settings(&self, colours: &WindowColours, cx: &Context<Self>) -> gpui::Div {
        let cursor = self.application.read(cx).settings().look.cursor;
        let look = SegmentedLook {
            name: "Cursor",
            colours,
        };
        let shapes = choices_of(CursorShape::ALL, cursor, cursor_text);
        let shapes = segmented(&look, shapes, |shape| {
            cx.listener(move |page, _, _, cx| page.change(SettingChange::Cursor(shape), cx))
        });
        let title = SettingTitle::heading(SettingName::Cursor, look.name);
        div().child(self.resetting(cx).title(title)).child(shapes)
    }

    fn tab_row_settings(&self, colours: &WindowColours, cx: &Context<Self>) -> gpui::Div {
        let tab_rows = self.application.read(cx).settings().look.tab_rows;
        let look = SegmentedLook {
            name: "Tab rows",
            colours,
        };
        let heights = choices_of(TabRows::ALL, tab_rows, tab_rows_text);
        let heights = segmented(&look, heights, |rows| {
            cx.listener(move |page, _, _, cx| page.change(SettingChange::TabRows(rows), cx))
        });
        let title = SettingTitle::heading(SettingName::TabRows, look.name);
        div().child(self.resetting(cx).title(title)).child(heights)
    }
}

fn look_for_fonts(place: &mut InWindow<'_, '_, LookPage>) -> Task<()> {
    let InWindow { window, cx } = place;
    let search = monospace_fonts(cx);
    cx.spawn_in(window, async move |page, cx| {
        let fonts = search.await;
        let _ = page.update_in(cx, |page, window, cx| {
            page.fonts = fonts;
            page.follow_application(InWindow { window, cx });
        });
    })
}

fn fonts_to_choose(fonts: &[String], application: &Application) -> SelectContent<String> {
    let chosen = application.settings().look.font_family.clone();
    let is_missing = !fonts.contains(&chosen);
    let missing = is_missing.then(|| chosen.clone());
    let items = fonts.iter().cloned().chain(missing).map(|name| SelectItem {
        title: name.clone().into(),
        value: name,
    });
    SelectContent {
        offers_search: true,
        label: FONT_LABEL,
        items: items.collect(),
        chosen,
    }
}

fn zooms_to_choose(application: &Application) -> SelectContent<u16> {
    let items = LookSettings::APP_ZOOM_STEPS.map(|percent| SelectItem {
        title: format!("{percent}%").into(),
        value: percent,
    });
    SelectContent {
        offers_search: false,
        label: APP_ZOOM_LABEL,
        items: items.into(),
        chosen: application.settings().look.app_zoom,
    }
}

impl Render for LookPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colours = *self.application.read(cx).appearance().colours();
        let app_zoom = SettingTitle::label(SettingName::AppZoom, APP_ZOOM_LABEL);
        div()
            .pt(sized(PAGE_TOP))
            .child(self.resetting(cx).title(app_zoom))
            .child(self.app_zoom.drawn())
            .child(self.theme_settings(&colours, cx))
            .child(self.colours(&colours, cx))
            .child(self.text_settings(&colours, cx))
            .child(self.window_settings(&colours, cx))
            .child(self.cursor_settings(&colours, cx))
            .child(self.tab_row_settings(&colours, cx))
    }
}
