use laravel::db::Condition;

const MAX_WORDS: usize = 8;

pub fn split(search: &str) -> Vec<&str> {
    search.split_whitespace().take(MAX_WORDS).collect()
}

pub fn every_word(search: &str, matches: impl Fn(&str) -> Condition) -> Condition {
    split(search)
        .into_iter()
        .map(&matches)
        .reduce(|found, word| found & word)
        .unwrap_or_else(|| matches(search))
}

pub fn contained_in(text: &str, search: &str) -> bool {
    let text = text.to_lowercase();

    search.to_lowercase().split_whitespace().all(|word| text.contains(word))
}
