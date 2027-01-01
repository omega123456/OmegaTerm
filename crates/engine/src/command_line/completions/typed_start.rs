#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TypedStart<'typed> {
    text: &'typed str,
}

impl<'typed> TypedStart<'typed> {
    pub const fn new(text: &'typed str) -> Self {
        Self { text }
    }

    pub fn begins_in_any_case(&self, candidate: &str) -> bool {
        candidate
            .to_lowercase()
            .starts_with(&self.text.to_lowercase())
    }

    pub fn best_matches<Candidate>(
        &self,
        candidates: impl IntoIterator<Item = Candidate>,
        text_of: impl Fn(&Candidate) -> &str,
    ) -> Vec<Candidate> {
        let mut matches: Vec<Candidate> = candidates
            .into_iter()
            .filter(|candidate| self.begins_in_any_case(text_of(candidate)))
            .collect();
        let begins_in_typed_case =
            |candidate: &Candidate| text_of(candidate).starts_with(self.text);
        let prefers_typed_case =
            self.has_capital_letter() && matches.iter().any(begins_in_typed_case);
        if prefers_typed_case {
            matches.retain(begins_in_typed_case);
        }
        matches
    }

    fn has_capital_letter(&self) -> bool {
        self.text.chars().any(char::is_uppercase)
    }
}
