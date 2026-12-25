use std::ffi::OsStr;
use std::time::Duration;

use super::changes::ShownChanges;
use super::folder::ShownPath;
use super::user::UserKind;
use super::written::PromptWord;
use super::{PromptFacts, fitting::Saving};
use crate::contract::colour_roles::ColourRole;
use crate::contract::prompt::{FolderStyle, PromptPart, PromptSettings};
use crate::elapsed::elapsed_text;
use crate::project::readable;

const BETWEEN_USER_AND_SERVER: char = '@';
const CLOCK_FORMAT: &str = "%H:%M";

pub(super) struct PartWriter<'prompt> {
    pub facts: &'prompt PromptFacts,
    pub settings: &'prompt PromptSettings,
    pub savings: &'prompt [Saving],
}

#[derive(Default)]
struct LineOfParts {
    words: Vec<PromptWord>,
    last_part: Option<PromptPart>,
}

impl PartWriter<'_> {
    pub fn line(&self) -> Vec<PromptWord> {
        let mut line = LineOfParts::default();
        for part in self.settings.parts.parts() {
            self.add_part(*part, &mut line);
        }
        line.words
    }

    fn add_part(&self, part: PromptPart, line: &mut LineOfParts) {
        let words = self.words_of(part);
        if words.is_empty() {
            return;
        }
        let needs_gap = line.last_part.is_some() && !self.touches(part, line.last_part);
        line.words.extend(needs_gap.then(PromptWord::gap));
        line.words.extend(words);
        line.last_part = Some(part);
    }

    fn touches(&self, part: PromptPart, part_before: Option<PromptPart>) -> bool {
        let follows_branch = part_before == Some(PromptPart::Branch);
        let is_mark = part == PromptPart::Changes
            && self
                .changes()
                .is_some_and(|changes| changes.starts_with_mark());
        follows_branch && is_mark
    }

    fn changes(&self) -> Option<ShownChanges> {
        Some(ShownChanges {
            changes: self.facts.changes?,
            has_mark: !self.savings.contains(&Saving::WithoutMark),
            has_arrows: !self.savings.contains(&Saving::WithoutArrows),
        })
    }

    fn words_of(&self, part: PromptPart) -> Vec<PromptWord> {
        if part == PromptPart::Username {
            return self.user_and_server();
        }
        let is_left_out = !self.settings.shows(part) || self.saves_room_without(part);
        if is_left_out {
            return Vec::new();
        }
        let role = self.settings.role_of(part);
        if part == PromptPart::Changes {
            let changes = self.changes();
            return changes.map_or_else(Vec::new, |changes| changes.words(role));
        }
        self.text_of(part)
            .map(|text| PromptWord { text, role })
            .into_iter()
            .collect()
    }

    fn saves_room_without(&self, part: PromptPart) -> bool {
        self.savings.contains(&Saving::Without(part))
    }

    fn text_of(&self, part: PromptPart) -> Option<String> {
        match part {
            PromptPart::Username | PromptPart::Changes => None,
            PromptPart::Folder => Some(self.folder()),
            PromptPart::Branch => self.branch(),
            PromptPart::Exit => self.failure(),
            PromptPart::Time => self.time(),
            PromptPart::Clock => self.clock(),
        }
    }

    fn user_and_server(&self) -> Vec<PromptWord> {
        let Some(server) = &self.facts.server else {
            return self.user().into_iter().collect();
        };
        let user = self.user().map(|mut user| {
            user.text.push(BETWEEN_USER_AND_SERVER);
            user
        });
        let server = PromptWord {
            text: server.to_string(),
            role: ColourRole::FishColorHost,
        };
        user.into_iter().chain([server]).collect()
    }

    fn user(&self) -> Option<PromptWord> {
        let user = &self.facts.user;
        let name = readable(OsStr::new(&user.name));
        if name.is_empty() || !self.shows_user(user.kind) {
            return None;
        }
        let role = match user.kind {
            UserKind::Own => self.settings.role_of(PromptPart::Username),
            UserKind::Other => ColourRole::Foreground,
            UserKind::Administrator => ColourRole::Red,
        };
        Some(PromptWord { text: name, role })
    }

    fn shows_user(&self, kind: UserKind) -> bool {
        if kind != UserKind::Own {
            return true;
        }
        let username = PromptPart::Username;
        self.settings.shows(username) && !self.saves_room_without(username)
    }

    fn folder(&self) -> String {
        let path = ShownPath::of(self.facts);
        let is_room_scarce = self.savings.contains(&Saving::ShorterFolder);
        match self.settings.folder {
            FolderStyle::Name => path.last_name(),
            FolderStyle::Always => path.with_short_parents(),
            FolderStyle::WhenNeeded if is_room_scarce => path.with_short_parents(),
            FolderStyle::WhenNeeded => path.whole(),
        }
    }

    fn branch(&self) -> Option<String> {
        let branch = self.facts.branch.as_ref()?;
        Some(readable(OsStr::new(branch)))
    }

    fn failure(&self) -> Option<String> {
        let failure = self.facts.last_status.filter(|_| self.facts.has_failed())?;
        Some(format!("exit {}", failure.0))
    }

    fn time(&self) -> Option<String> {
        let shortest_shown = Duration::from_secs(self.settings.time_from_seconds.into());
        let duration = self.facts.last_duration?;
        let is_long_enough = duration >= shortest_shown;
        is_long_enough.then(|| format!("took {}", elapsed_text(duration)))
    }

    fn clock(&self) -> Option<String> {
        let appeared = self.facts.appeared?;
        Some(appeared.strftime(CLOCK_FORMAT).to_string())
    }
}
