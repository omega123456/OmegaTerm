use std::rc::Rc;
use std::sync::Arc;

use gpui::{Pixels, Point};
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::ColourPalette;
use omegaterm_engine::contract::requests::PaneRequest;
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::shells::CommandLineKind;
use omegaterm_engine::contract::snapshot::LinkTarget;

pub type RequestSender = Rc<dyn Fn(PaneRequest)>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MatchKeys {
    pub next: Option<String>,
    pub previous: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PaneLook {
    pub settings: Arc<Settings>,
    pub palette: Arc<ColourPalette>,
    pub match_keys: MatchKeys,
    pub scroll_to_bottom_keys: Option<String>,
}

pub struct PaneSetup {
    pub look: PaneLook,
    pub command_line: CommandLineKind,
    pub send_request: RequestSender,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PaneMessage {
    AsksToPaste { text: String },
    AsksForMenu { position: Point<Pixels> },
    ColourRoleChosen(ColourRole),
    LinkChosen(LinkTarget),
    PersonTyped,
}
