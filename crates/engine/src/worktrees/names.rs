use super::folder::{free_name, is_same_name};

const MOST_TRIES: usize = 50;
const QUALITIES: [&str; 24] = [
    "amber", "brave", "bright", "calm", "clever", "early", "gentle", "golden", "happy", "kind",
    "lively", "lucky", "merry", "mild", "plain", "proud", "quick", "quiet", "silver", "steady",
    "sunny", "swift", "warm", "wise",
];
const ANIMALS: [&str; 24] = [
    "badger", "beaver", "crane", "dolphin", "falcon", "finch", "fox", "gecko", "hare", "heron",
    "ibis", "koala", "lynx", "marten", "moth", "newt", "otter", "owl", "panda", "puffin", "robin",
    "seal", "swan", "wren",
];

pub fn suggested_name(taken: &[String]) -> String {
    let is_free = |name: &String| !taken.iter().any(|other| is_same_name(other, name));
    let mut tries = (0..MOST_TRIES).map(|_| random_name());
    tries
        .find(is_free)
        .unwrap_or_else(|| free_name(random_name(), taken))
}

fn random_name() -> String {
    let mut choice = [0; 2];
    let _ = getrandom::fill(&mut choice);
    let [quality, animal] = choice;
    let quality = QUALITIES[usize::from(quality) % QUALITIES.len()];
    let animal = ANIMALS[usize::from(animal) % ANIMALS.len()];
    format!("{quality}-{animal}")
}
