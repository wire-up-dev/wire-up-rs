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

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Closeness {
    Exact,
    StartsWith,
    Phrase,
    Words,
}

pub fn closeness(text: &str, search: &str) -> Closeness {
    let text = text.trim().to_lowercase();
    let search = search.trim().to_lowercase();

    if text == search {
        Closeness::Exact
    } else if text.starts_with(&search) {
        Closeness::StartsWith
    } else if text.contains(&search) {
        Closeness::Phrase
    } else {
        Closeness::Words
    }
}
