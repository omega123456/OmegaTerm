const BYTE_ORDER_MARK: char = '\u{feff}';
const WINDOWS_LINE_END: &str = "\r\n";
const PLAIN_LINE_END: &str = "\n";

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct TextFormat {
    has_byte_order_mark: bool,
    has_windows_line_ends: bool,
    has_open_last_line: bool,
}

impl TextFormat {
    pub fn of(text: &str) -> Self {
        Self {
            has_byte_order_mark: text.starts_with(BYTE_ORDER_MARK),
            has_windows_line_ends: text.contains(WINDOWS_LINE_END),
            has_open_last_line: !text.is_empty() && !text.ends_with(PLAIN_LINE_END),
        }
    }

    pub fn remove_from(text: &str) -> String {
        text.trim_start_matches(BYTE_ORDER_MARK)
            .replace(WINDOWS_LINE_END, PLAIN_LINE_END)
    }

    pub fn apply_to(self, plain_text: &str) -> String {
        let plain_text = self.with_same_last_line(plain_text);
        self.with_byte_order_mark(self.with_line_ends(plain_text))
    }

    fn with_same_last_line(self, plain_text: &str) -> &str {
        if !self.has_open_last_line {
            return plain_text;
        }
        plain_text
            .strip_suffix(PLAIN_LINE_END)
            .unwrap_or(plain_text)
    }

    fn with_line_ends(self, plain_text: &str) -> String {
        if !self.has_windows_line_ends {
            return plain_text.into();
        }
        plain_text.replace(PLAIN_LINE_END, WINDOWS_LINE_END)
    }

    fn with_byte_order_mark(self, text: String) -> String {
        if !self.has_byte_order_mark {
            return text;
        }
        format!("{BYTE_ORDER_MARK}{text}")
    }
}
