#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum MatchRank {
    NameStarts,
    WordsStart,
    NameContains,
    Related,
}

pub struct SearchedTexts<'row> {
    pub name: &'row str,
    pub related: Vec<String>,
}

impl MatchRank {
    pub fn of(searched: &SearchedTexts<'_>, query: &str) -> Option<Self> {
        let name = searched.name.to_lowercase();
        let typed_words: Vec<&str> = query.split_whitespace().collect();
        if name.starts_with(query) {
            return Some(Self::NameStarts);
        }
        if typed_words.iter().all(|typed| starts_a_word(&name, typed)) {
            return Some(Self::WordsStart);
        }
        if name.contains(query) {
            return Some(Self::NameContains);
        }
        let everything = format!("{name}\n{}", searched.related.join("\n")).to_lowercase();
        let is_related = typed_words.iter().all(|typed| everything.contains(typed));
        is_related.then_some(Self::Related)
    }
}

fn starts_a_word(name: &str, typed: &str) -> bool {
    name.split(|character: char| !character.is_alphanumeric())
        .any(|word| word.starts_with(typed))
}
