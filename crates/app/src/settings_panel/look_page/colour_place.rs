use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::{Colour, ColourPalette};
use omegaterm_engine::contract::layout::{ColourOwner, OwnColours};
use omegaterm_engine::contract::settings::ColourChange;

use crate::application::settings_view::{ColourUndo, ScopedColourChange};
use crate::application::state::Application;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ColourScope {
    Everywhere,
    Group,
    Tab,
}

impl ColourScope {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Everywhere => "Everywhere",
            Self::Group => "This group",
            Self::Tab => "This tab",
        }
    }

    pub fn possible_in(application: &Application) -> Vec<Self> {
        [Self::Everywhere, Self::Group, Self::Tab]
            .into_iter()
            .filter(|scope| scope.is_possible_in(application))
            .collect()
    }

    pub fn is_possible_in(self, application: &Application) -> bool {
        self == Self::Everywhere || self.owner(application).is_some()
    }

    fn owner(self, application: &Application) -> Option<ColourOwner> {
        let tab = application.workspace().active_tab()?;
        match self {
            Self::Everywhere => None,
            Self::Group => tab.group.map(ColourOwner::Group),
            Self::Tab => Some(ColourOwner::Tab(tab.id)),
        }
    }

    fn own_colours(self, application: &Application) -> Option<OwnColours> {
        let owner = self.owner(application)?;
        application.workspace().own_colours(owner)
    }

    pub fn palette(self, application: &Application) -> ColourPalette {
        let of_group = Self::Group.own_colours(application);
        let of_tab = Self::Tab.own_colours(application);
        let changes = match self {
            Self::Everywhere => [None, None],
            Self::Group => [of_group, None],
            Self::Tab => [of_group, of_tab],
        };
        let changes = changes.iter().flatten().map(|own| &own.colours);
        application.appearance().palette_with(changes)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct ColourPlace {
    pub role: ColourRole,
    pub scope: ColourScope,
}

impl ColourPlace {
    pub fn colour_in_use(self, application: &Application) -> Colour {
        self.scope.palette(application).colour(self.role)
    }

    pub fn own_colour(self, application: &Application) -> Option<Colour> {
        self.own_colours(application).map_or_else(
            || application.settings().colors.get(&self.role).copied(),
            |own| own.colours.get(&self.role).copied(),
        )
    }

    fn own_colours(self, application: &Application) -> Option<OwnColours> {
        if self.role.belongs_to_whole_window() {
            return None;
        }
        self.scope.own_colours(application)
    }

    pub fn change_to(self, colour: Colour, application: &Application) -> ScopedColourChange {
        ScopedColourChange {
            change: ColourChange {
                role: self.role,
                colour: Some(colour),
            },
            before: self.own_colours(application),
            undo: ColourUndo::TogetherWithDragging,
        }
    }

    pub fn change_back_to(
        self,
        own_colour: Option<Colour>,
        application: &Application,
    ) -> ScopedColourChange {
        ScopedColourChange {
            change: ColourChange {
                role: self.role,
                colour: own_colour,
            },
            before: self.own_colours(application),
            undo: ColourUndo::InOneStep,
        }
    }
}
