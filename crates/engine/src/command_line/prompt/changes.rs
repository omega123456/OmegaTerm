use super::written::PromptWord;
use crate::contract::colour_roles::ColourRole;
use crate::git_changes::GitChanges;

const CHANGED_FILES: &str = "*";
const TO_PUSH: char = '↑';
const TO_PULL: char = '↓';

pub(super) struct ShownChanges {
    pub changes: GitChanges,
    pub has_mark: bool,
    pub has_arrows: bool,
}

impl ShownChanges {
    pub fn starts_with_mark(&self) -> bool {
        self.has_mark && self.changes.has_changed_files
    }

    pub fn words(&self, role: ColourRole) -> Vec<PromptWord> {
        let mark = self.starts_with_mark().then(|| CHANGED_FILES.to_owned());
        let texts = mark.into_iter().chain(self.arrows());
        let words = texts.map(|text| [PromptWord::gap(), PromptWord { text, role }]);
        words.flatten().skip(1).collect()
    }

    fn arrows(&self) -> Vec<String> {
        if !self.has_arrows {
            return Vec::new();
        }
        let to_push = arrow(TO_PUSH, self.changes.to_push);
        let to_pull = arrow(TO_PULL, self.changes.to_pull);
        to_push.into_iter().chain(to_pull).collect()
    }
}

fn arrow(direction: char, count: u32) -> Option<String> {
    (count > 0).then(|| format!("{direction}{count}"))
}
