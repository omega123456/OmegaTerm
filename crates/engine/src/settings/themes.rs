use crate::contract::colour_roles::ColourRole;
use crate::contract::colours::{Colour, ColourChanges, ColourPalette};
use crate::contract::settings::ThemeName;
use enum_map::enum_map;

use super::contrast::mix;

const TAB_BAR_TINT_IN_THOUSANDTHS: u32 = 50;
const BRIGHT_TINT_IN_THOUSANDTHS: u32 = 250;

struct BaseColours {
    background: Colour,
    foreground: Colour,
    grey: Colour,
    selection: Colour,
    red: Colour,
    green: Colour,
    yellow: Colour,
    blue: Colour,
    magenta: Colour,
    cyan: Colour,
}

const MOCHA: BaseColours = BaseColours {
    background: Colour::from_hex(0x1e1e2e),
    foreground: Colour::from_hex(0xcdd6f4),
    grey: Colour::from_hex(0x9399b2),
    selection: Colour::from_hex(0x45475a),
    red: Colour::from_hex(0xf38ba8),
    green: Colour::from_hex(0xa6e3a1),
    yellow: Colour::from_hex(0xf9e2af),
    blue: Colour::from_hex(0x89b4fa),
    magenta: Colour::from_hex(0xcba6f7),
    cyan: Colour::from_hex(0x94e2d5),
};

const GRUVBOX: BaseColours = BaseColours {
    background: Colour::from_hex(0x282828),
    foreground: Colour::from_hex(0xebdbb2),
    grey: Colour::from_hex(0xa89984),
    selection: Colour::from_hex(0x504945),
    red: Colour::from_hex(0xfb4934),
    green: Colour::from_hex(0xb8bb26),
    yellow: Colour::from_hex(0xfabd2f),
    blue: Colour::from_hex(0x83a598),
    magenta: Colour::from_hex(0xd3869b),
    cyan: Colour::from_hex(0x8ec07c),
};

const NORD: BaseColours = BaseColours {
    background: Colour::from_hex(0x2e3440),
    foreground: Colour::from_hex(0xd8dee9),
    grey: Colour::from_hex(0xa3adbf),
    selection: Colour::from_hex(0x434c5e),
    red: Colour::from_hex(0xbf616a),
    green: Colour::from_hex(0xa3be8c),
    yellow: Colour::from_hex(0xebcb8b),
    blue: Colour::from_hex(0x81a1c1),
    magenta: Colour::from_hex(0xb48ead),
    cyan: Colour::from_hex(0x88c0d0),
};

const GRAPHITE: BaseColours = BaseColours {
    background: Colour::from_hex(0x1c1e20),
    foreground: Colour::from_hex(0xeceef0),
    grey: Colour::from_hex(0xa3a8ae),
    selection: Colour::from_hex(0x3b4149),
    red: Colour::from_hex(0xff7b7b),
    green: Colour::from_hex(0x93d68d),
    yellow: Colour::from_hex(0xecc66f),
    blue: Colour::from_hex(0x7db8f7),
    magenta: Colour::from_hex(0xd5a3f0),
    cyan: Colour::from_hex(0x79d4d8),
};

const PAPER: BaseColours = BaseColours {
    background: Colour::from_hex(0xfbfaf6),
    foreground: Colour::from_hex(0x23262e),
    grey: Colour::from_hex(0x646976),
    selection: Colour::from_hex(0xcfdcf7),
    red: Colour::from_hex(0xb8213a),
    green: Colour::from_hex(0x2c7030),
    yellow: Colour::from_hex(0x855800),
    blue: Colour::from_hex(0x2459c4),
    magenta: Colour::from_hex(0x8437a8),
    cyan: Colour::from_hex(0x0b6675),
};

const HIGH_CONTRAST: BaseColours = BaseColours {
    background: Colour::from_hex(0x000000),
    foreground: Colour::from_hex(0xffffff),
    grey: Colour::from_hex(0xc4c4c4),
    selection: Colour::from_hex(0x0b3d91),
    red: Colour::from_hex(0xff8080),
    green: Colour::from_hex(0x7dff7d),
    yellow: Colour::from_hex(0xffe14d),
    blue: Colour::from_hex(0x8cc2ff),
    magenta: Colour::from_hex(0xf0a6ff),
    cyan: Colour::from_hex(0x7df3ff),
};

const READABLE_GRUVBOX_QUIET: Colour = Colour::from_hex(0xc2b59e);
const READABLE_GRUVBOX_ACCENT: Colour = Colour::from_hex(0x93b0a5);
const READABLE_GRUVBOX_FAILED: Colour = Colour::from_hex(0xfd8b7e);
const READABLE_NORD_QUIET: Colour = Colour::from_hex(0xbcc4d2);
const READABLE_NORD_ACCENT: Colour = Colour::from_hex(0xa5bbd2);
const READABLE_NORD_DONE: Colour = Colour::from_hex(0xa8c192);
const READABLE_NORD_FAILED: Colour = Colour::from_hex(0xddadb1);

pub fn theme_palette(theme: ThemeName) -> ColourPalette {
    match theme {
        ThemeName::TokyoNight => ColourPalette::default(),
        ThemeName::Mocha => MOCHA.palette(),
        ThemeName::Gruvbox => GRUVBOX
            .palette()
            .with_changes(&readable_gruvbox_interface()),
        ThemeName::Nord => NORD.palette().with_changes(&readable_nord_interface()),
        ThemeName::Graphite => GRAPHITE.palette(),
        ThemeName::Paper => PAPER.palette(),
        ThemeName::HighContrast => HIGH_CONTRAST.palette(),
    }
}

pub fn palette_with_changes<'changes>(
    theme: ThemeName,
    changes_from_widest_to_narrowest: impl IntoIterator<Item = &'changes ColourChanges>,
) -> ColourPalette {
    changes_from_widest_to_narrowest
        .into_iter()
        .fold(theme_palette(theme), ColourPalette::with_changes)
}

fn readable_gruvbox_interface() -> ColourChanges {
    ColourChanges::from([
        (ColourRole::QuietText, READABLE_GRUVBOX_QUIET),
        (ColourRole::Accent, READABLE_GRUVBOX_ACCENT),
        (ColourRole::AgentWorking, READABLE_GRUVBOX_ACCENT),
        (ColourRole::AgentFailed, READABLE_GRUVBOX_FAILED),
    ])
}

fn readable_nord_interface() -> ColourChanges {
    ColourChanges::from([
        (ColourRole::QuietText, READABLE_NORD_QUIET),
        (ColourRole::Accent, READABLE_NORD_ACCENT),
        (ColourRole::AgentWorking, READABLE_NORD_ACCENT),
        (ColourRole::AgentDone, READABLE_NORD_DONE),
        (ColourRole::AgentFailed, READABLE_NORD_FAILED),
    ])
}

impl BaseColours {
    fn palette(&self) -> ColourPalette {
        ColourPalette::new(enum_map! { role => self.colour_of(role) })
    }

    fn colour_of(&self, role: ColourRole) -> Colour {
        self.terminal_colour(role)
            .or_else(|| self.command_line_colour(role))
            .or_else(|| self.completion_list_colour(role))
            .or_else(|| self.interface_colour(role))
            .unwrap_or(self.foreground)
    }

    fn black(&self) -> Colour {
        self.brightened(self.background)
    }

    fn brightened(&self, colour: Colour) -> Colour {
        mix(colour, self.foreground, BRIGHT_TINT_IN_THOUSANDTHS)
    }

    fn tab_bar(&self) -> Colour {
        mix(
            self.background,
            self.foreground,
            TAB_BAR_TINT_IN_THOUSANDTHS,
        )
    }

    fn terminal_colour(&self, role: ColourRole) -> Option<Colour> {
        match role {
            ColourRole::Background => Some(self.background),
            ColourRole::Cursor | ColourRole::Blue => Some(self.blue),
            ColourRole::Selection => Some(self.selection),
            ColourRole::Black => Some(self.black()),
            ColourRole::Red => Some(self.red),
            ColourRole::Green => Some(self.green),
            ColourRole::Yellow => Some(self.yellow),
            ColourRole::Magenta => Some(self.magenta),
            ColourRole::Cyan => Some(self.cyan),
            ColourRole::BrightBlack => Some(self.brightened(self.black())),
            ColourRole::BrightRed => Some(self.brightened(self.red)),
            ColourRole::BrightGreen => Some(self.brightened(self.green)),
            ColourRole::BrightYellow => Some(self.brightened(self.yellow)),
            ColourRole::BrightBlue => Some(self.brightened(self.blue)),
            ColourRole::BrightMagenta => Some(self.brightened(self.magenta)),
            ColourRole::BrightCyan => Some(self.brightened(self.cyan)),
            _ => None,
        }
    }

    const fn command_line_colour(&self, role: ColourRole) -> Option<Colour> {
        match role {
            ColourRole::FishColorCommand | ColourRole::FishColorRedirection => Some(self.cyan),
            ColourRole::FishColorKeyword
            | ColourRole::FishColorOption
            | ColourRole::FishColorEscape => Some(self.magenta),
            ColourRole::FishColorQuote | ColourRole::FishColorHostRemote => Some(self.yellow),
            ColourRole::FishColorError
            | ColourRole::FishColorCwdRoot
            | ColourRole::FishColorStatus => Some(self.red),
            ColourRole::FishColorAutosuggestion
            | ColourRole::FishColorComment
            | ColourRole::FishColorCancel => Some(self.grey),
            ColourRole::FishColorOperator
            | ColourRole::FishColorCwd
            | ColourRole::FishColorUser => Some(self.green),
            ColourRole::FishColorEnd | ColourRole::FishColorValidPath => Some(self.blue),
            ColourRole::FishColorSelection | ColourRole::FishColorSearchMatch => {
                Some(self.selection)
            }
            _ => None,
        }
    }

    const fn completion_list_colour(&self, role: ColourRole) -> Option<Colour> {
        match role {
            ColourRole::FishPagerColorBackground
            | ColourRole::FishPagerColorSecondaryBackground => Some(self.background),
            ColourRole::FishPagerColorDescription
            | ColourRole::FishPagerColorSecondaryDescription => Some(self.grey),
            ColourRole::FishPagerColorPrefix
            | ColourRole::FishPagerColorSecondaryPrefix
            | ColourRole::FishPagerColorSelectedPrefix => Some(self.cyan),
            ColourRole::FishPagerColorProgress => Some(self.yellow),
            ColourRole::FishPagerColorSelectedBackground => Some(self.selection),
            _ => None,
        }
    }

    fn interface_colour(&self, role: ColourRole) -> Option<Colour> {
        match role {
            ColourRole::TabBar => Some(self.tab_bar()),
            ColourRole::QuietText => Some(self.brightened(self.grey)),
            ColourRole::Accent | ColourRole::AgentWorking => Some(self.blue),
            ColourRole::AgentNeedsYou => Some(self.yellow),
            ColourRole::AgentDone => Some(self.green),
            ColourRole::AgentFailed => Some(self.red),
            _ => None,
        }
    }
}
