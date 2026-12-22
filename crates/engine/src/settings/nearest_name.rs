const MOST_TYPING_MISTAKES: usize = 3;
const LETTERS_PER_MISTAKE: usize = 2;

pub fn unknown_name_message(kind: &str, name: &str, known_names: &[&str]) -> String {
    let nearest = nearest_name(name, known_names);
    let suggestion =
        nearest.map_or_else(String::new, |known| format!(" Did you mean \"{known}\"?"));
    format!("There is no {kind} called \"{name}\".{suggestion}")
}

pub fn nearest_name<'names>(name: &str, known_names: &[&'names str]) -> Option<&'names str> {
    known_names
        .iter()
        .copied()
        .min_by_key(|known| typing_mistakes_between(name, known))
        .filter(|nearest| typing_mistakes_between(name, nearest) <= likely_mistakes_in(name))
}

fn likely_mistakes_in(name: &str) -> usize {
    (name.chars().count() / LETTERS_PER_MISTAKE).clamp(1, MOST_TYPING_MISTAKES)
}

fn typing_mistakes_between(typed: &str, known: &str) -> usize {
    let first_row: Vec<usize> = (0..=known.chars().count()).collect();
    let last_row = typed.chars().fold(first_row, |distances, letter| {
        next_distances(&distances, letter, known)
    });
    last_row.last().copied().unwrap_or_default()
}

fn next_distances(distances: &[usize], letter: char, known: &str) -> Vec<usize> {
    let mut next = vec![distances[0] + 1];
    for (position, known_letter) in known.chars().enumerate() {
        let replacing = distances[position] + usize::from(letter != known_letter);
        let removing = distances[position + 1] + 1;
        let adding = next[position] + 1;
        next.push(replacing.min(removing).min(adding));
    }
    next
}
