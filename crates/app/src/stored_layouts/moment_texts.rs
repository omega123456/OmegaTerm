use jiff::civil::{Date, DateTime};
use omegaterm_engine::contract::stored_layouts::{Replacement, Snapshot};

use crate::application::state::Application;

const NAME_FORMAT: &str = "Layout, %-d %b %H:%M";
const TIME_FORMAT: &str = "%H:%M";
const DAY_THIS_YEAR_FORMAT: &str = "%a %-d %b";
const DAY_OF_ANOTHER_YEAR_FORMAT: &str = "%-d %b %Y";

pub fn suggested_name(taken: DateTime) -> String {
    taken.strftime(NAME_FORMAT).to_string()
}

pub fn manual_snapshot_name(taken: DateTime, today: Date) -> String {
    let day = capitalised(&day_text(taken.date(), today));
    format!("{day}, {}", taken.strftime(TIME_FORMAT))
}

pub fn daily_snapshot_name(taken: DateTime, today: Date) -> String {
    format!("Start of {}", day_text(taken.date(), today))
}

pub fn way_back_text(replacement: &Replacement) -> String {
    match replacement {
        Replacement::Loaded(name) => format!("Before you loaded {name}"),
        Replacement::Reloaded(name) => format!("Before you reloaded {name}"),
        Replacement::Restored => "Before the last restore".into(),
    }
}

impl Application {
    pub fn name_of_snapshot(&self, snapshot: &Snapshot) -> String {
        let today = self.system().local_time().date();
        let is_daily = self
            .stored_layouts()
            .snapshots()
            .daily
            .iter()
            .any(|daily| daily.id == snapshot.id);
        if is_daily {
            return daily_snapshot_name(snapshot.taken, today);
        }
        manual_snapshot_name(snapshot.taken, today)
    }
}

fn day_text(day: Date, today: Date) -> String {
    if day == today {
        return "today".into();
    }
    if day.tomorrow().is_ok_and(|next_day| next_day == today) {
        return "yesterday".into();
    }
    if day.year() == today.year() {
        return day.strftime(DAY_THIS_YEAR_FORMAT).to_string();
    }
    day.strftime(DAY_OF_ANOTHER_YEAR_FORMAT).to_string()
}

fn capitalised(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().map(|letter| letter.to_ascii_uppercase());
    first.into_iter().chain(letters).collect()
}
