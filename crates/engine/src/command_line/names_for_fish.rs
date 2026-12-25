use crate::shells::names::ShellNames;

const MOST_NEW_COMMANDS_AT_ONCE: usize = 200;

#[derive(Debug, Default)]
pub struct NamesForFish {
    known: ShellNames,
    being_read: Option<ShellNames>,
    wanted: ShellNames,
}

impl NamesForFish {
    pub fn want(&mut self, names: ShellNames) {
        self.wanted = names;
    }

    pub fn variable(&self, name: &str) -> Option<&String> {
        self.wanted.variables.get(name)
    }

    pub fn next_script(&mut self) -> Option<String> {
        if self.being_read.is_some() {
            return None;
        }
        let next = self
            .known
            .step_towards(&self.wanted, MOST_NEW_COMMANDS_AT_ONCE);
        let script = next.fish_script_after(&self.known);
        if script.is_empty() {
            return None;
        }
        self.being_read = Some(next);
        Some(script)
    }

    pub fn note_read(&mut self) {
        if let Some(names) = self.being_read.take() {
            self.known = names;
        }
    }

    pub fn note_not_read(&mut self) {
        self.being_read = None;
    }
}
