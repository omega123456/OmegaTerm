use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::layout::{ColourOwner, OwnColours};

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
            .filter(|scope| *scope == Self::Everywhere || scope.owner(application).is_some())
            .collect()
    }

    fn owner(self, application: &Application) -> Option<ColourOwner> {
        let tab = application.workspace().active_tab()?;
        match self {
            Self::Everywhere => None,
            Self::Group => tab.group.map(ColourOwner::Group),
            Self::Tab => Some(ColourOwner::Tab(tab.id)),
        }
    }

    pub fn own_colours_for(
        self,
        role: ColourRole,
        application: &Application,
    ) -> Option<OwnColours> {
        let owner = self
            .owner(application)
            .filter(|_| !role.belongs_to_whole_window())?;
        application.workspace().own_colours(owner)
    }

    pub fn has_change(self, role: ColourRole, application: &Application) -> bool {
        self.own_colours_for(role, application).map_or_else(
            || application.settings().colors.contains_key(&role),
            |own| own.colours.contains_key(&role),
        )
    }
}
