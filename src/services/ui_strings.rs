use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::Serialize;

pub const AREAS: [(&str, &[&str]); 5] = [
    ("Account", &["site/account"]),
    ("Cart", &["site/cart"]),
    ("Sign in", &["auth"]),
    ("Site", &["site"]),
    ("Emails", &["mail"]),
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CatalogGroup {
    pub group: String,
    pub strings: Vec<String>,
}

pub fn catalog() -> &'static [CatalogGroup] {
    static CATALOG: OnceLock<Vec<CatalogGroup>> = OnceLock::new();

    CATALOG.get_or_init(|| scan(&laravel::config().app.resource_path("views")))
}

pub fn strings() -> Vec<String> {
    catalog()
        .iter()
        .flat_map(|group| group.strings.iter().cloned())
        .collect()
}

pub fn scan(views: &Path) -> Vec<CatalogGroup> {
    let mut seen = BTreeSet::new();
    let mut catalog = Vec::new();

    for (group, paths) in AREAS {
        let mut strings = Vec::new();

        for path in paths {
            for file in template_files(&views.join(path)) {
                let Ok(contents) = std::fs::read_to_string(&file) else {
                    continue;
                };
                for string in extract(&contents) {
                    if !string.is_empty() && seen.insert(string.clone()) {
                        strings.push(string);
                    }
                }
            }
        }

        if !strings.is_empty() {
            strings.sort();
            catalog.push(CatalogGroup {
                group: group.to_owned(),
                strings,
            });
        }
    }

    catalog
}

fn template_files(path: &Path) -> Vec<PathBuf> {
    if path.is_file() {
        return vec![path.to_path_buf()];
    }

    let Ok(entries) = std::fs::read_dir(path) else {
        return Vec::new();
    };

    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .flat_map(|entry| {
            if entry.is_dir() {
                template_files(&entry)
            } else if entry.extension().is_some_and(|extension| extension == "html") {
                vec![entry]
            } else {
                Vec::new()
            }
        })
        .collect();
    files.sort();

    files
}

pub fn extract(contents: &str) -> Vec<String> {
    let bytes = contents.as_bytes();
    let mut strings = Vec::new();
    let mut index = 0;

    while let Some(offset) = contents[index..].find("t(") {
        let start = index + offset;
        index = start + 2;

        let preceded_by_name = start > 0 && {
            let previous = bytes[start - 1];
            previous.is_ascii_alphanumeric() || previous == b'_' || previous == b'.'
        };
        if preceded_by_name {
            continue;
        }

        let rest = contents[index..].trim_start();
        let Some(quote) = rest.chars().next().filter(|quote| *quote == '\'' || *quote == '"') else {
            continue;
        };

        if let Some((string, consumed)) = quoted(&rest[1..], quote) {
            strings.push(string);
            index = contents.len() - rest.len() + 1 + consumed;
        }
    }

    strings
}

fn quoted(input: &str, quote: char) -> Option<(String, usize)> {
    let mut string = String::new();
    let mut characters = input.char_indices();

    while let Some((position, character)) = characters.next() {
        match character {
            '\\' => {
                let (_, escaped) = characters.next()?;
                string.push(match escaped {
                    'n' => '\n',
                    't' => '\t',
                    'r' => '\r',
                    other => other,
                });
            }
            character if character == quote => return Some((string, position + 1)),
            character => string.push(character),
        }
    }

    None
}
