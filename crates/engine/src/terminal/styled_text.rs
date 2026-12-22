use super::colour_marks::mark_of;
use crate::contract::colour_roles::ColourRole;
use crate::contract::snapshot::{CellColour, CellStyle, UnderlineShape};

const RESET: &str = "\x1b[0m";
const FOREGROUND_CODE: u8 = 38;
const BACKGROUND_CODE: u8 = 48;
const UNDERLINE_CODE: u8 = 58;

#[derive(Clone, Debug, Default)]
pub struct StyledText {
    text: String,
    style: CellStyle,
}

impl StyledText {
    pub fn add(&mut self, text: &str, style: CellStyle) {
        if style != self.style {
            self.text.push_str(&style_sequence(&style));
            self.style = style;
        }
        self.text.push_str(text);
    }

    pub fn add_coloured(&mut self, text: &str, role: ColourRole) {
        let style = CellStyle {
            foreground: CellColour::Role(role),
            ..CellStyle::default()
        };
        self.add(text, style);
    }

    pub fn finish(mut self) -> String {
        if self.style != CellStyle::default() {
            self.text.push_str(RESET);
        }
        self.text
    }
}

fn style_sequence(style: &CellStyle) -> String {
    let mut codes = vec!["0".to_string()];
    let switches = [
        Switch::new(style.is_bold, "1"),
        Switch::new(style.is_faint, "2"),
        Switch::new(style.is_italic, "3"),
        Switch::new(style.is_struck_through, "9"),
    ];
    codes.extend(switches.into_iter().filter_map(Switch::code));
    if style.foreground != CellColour::Role(ColourRole::Foreground) {
        codes.push(colour_code(FOREGROUND_CODE, style.foreground));
    }
    if style.background != CellColour::Role(ColourRole::Background) {
        codes.push(colour_code(BACKGROUND_CODE, style.background));
    }
    if let Some(underline) = style.underline {
        codes.push(underline_code(underline.shape).into());
        codes.extend(
            underline
                .colour
                .map(|colour| colour_code(UNDERLINE_CODE, colour)),
        );
    }
    format!("\x1b[{}m", codes.join(";"))
}

struct Switch {
    is_on: bool,
    code: &'static str,
}

impl Switch {
    const fn new(is_on: bool, code: &'static str) -> Self {
        Self { is_on, code }
    }

    fn code(self) -> Option<String> {
        self.is_on.then(|| self.code.into())
    }
}

const fn underline_code(shape: UnderlineShape) -> &'static str {
    match shape {
        UnderlineShape::Single => "4",
        UnderlineShape::Double => "4:2",
        UnderlineShape::Curly => "4:3",
        UnderlineShape::Dotted => "4:4",
        UnderlineShape::Dashed => "4:5",
    }
}

fn colour_code(kind: u8, colour: CellColour) -> String {
    let exact = match colour {
        CellColour::Indexed(number) => return format!("{kind};5;{number}"),
        CellColour::Role(role) => mark_of(role),
        CellColour::Exact(colour) => colour,
    };
    format!("{kind};2;{};{};{}", exact.red, exact.green, exact.blue)
}
