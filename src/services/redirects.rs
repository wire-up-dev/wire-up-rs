use std::collections::BTreeMap;

use laravel::cache;
use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde::{Deserialize, Serialize};

use crate::localization;
use crate::models::behaviours::{Content, HasPublishing, HasSlugs};
use crate::models::{NotFoundPath, Page, Record, RecordType, Redirect, Slug};
use crate::services::site_settings::SiteSettings;

pub const CACHE_KEY: &str = "redirects";

pub const MAX_PATH_LENGTH: usize = 500;

pub const NOT_FOUND_DAYS_KEPT: i64 = 30;

const MAX_HOPS: usize = 10;

const SYSTEM_SEGMENTS: [&str; 21] = [
    "admin",
    "livewire",
    "img",
    "og",
    "site-fonts",
    "stripe",
    "build",
    "storage",
    "mcp",
    "booking",
    "login",
    "register",
    "logout",
    "forgot-password",
    "reset-password",
    "two-factor-challenge",
    "verify-email",
    "account",
    "cart",
    "checkout",
    "pan",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RedirectOrigin {
    Manual,
    Automatic,
    Import,
}

impl RedirectOrigin {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Automatic => "automatic",
            Self::Import => "import",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Matched {
    pub id: i64,
    pub url: String,
    pub status: u16,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Rule {
    id: i64,
    to: String,
    status: u16,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Rules {
    exact: BTreeMap<String, Rule>,
    wildcards: Vec<(String, Rule)>,
}

pub async fn forget() {
    cache::forget(CACHE_KEY).await.ok();
}

pub async fn flush() -> laravel::Result<()> {
    db::after_commit(|| async {
        forget().await;

        Ok(())
    })
    .await
}

pub fn normalize_path(path: &str) -> String {
    let decoded = raw_decode(path).to_lowercase();
    let trimmed = decoded.trim_matches(|character| matches!(character, ' ' | '\t' | '\n' | '\r' | '\0' | '\x0B' | '/'));
    let mut normalized = String::with_capacity(trimmed.len() + 1);

    for character in format!("/{trimmed}").chars() {
        if character != '/' || !normalized.ends_with('/') {
            normalized.push(character);
        }
    }

    normalized
}

pub fn normalize_from(input: &str) -> String {
    let input = input.trim();
    let without_fragment = input.split_once('#').map_or(input, |(before, _)| before);
    let (path, query) = without_fragment
        .split_once('?')
        .map_or((without_fragment, None), |(path, query)| (path, Some(query)));
    let path = normalize_path(without_authority(path));
    let query = match query {
        Some(query) if !is_wildcard(&path) => normalize_query(query),
        _ => String::new(),
    };

    if query.is_empty() {
        path
    } else {
        format!("{path}?{query}")
    }
}

pub fn normalize_to(input: &str) -> String {
    let input = input.trim();

    if input.contains("://") || input.starts_with("//") {
        input.to_owned()
    } else {
        normalize_from(input)
    }
}

pub fn normalize_query(query: &str) -> String {
    query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            (form_decode(key), form_decode(value))
        })
        .filter(|(key, _)| !key.is_empty())
        .collect::<BTreeMap<_, _>>()
        .into_iter()
        .map(|(key, value)| format!("{}={}", raw_encode(&key), raw_encode(&value)))
        .collect::<Vec<_>>()
        .join("&")
}

pub fn is_external(target: &str) -> bool {
    let lower = target.get(..8).unwrap_or(target).to_ascii_lowercase();

    lower.starts_with("http://") || lower.starts_with("https://")
}

pub fn is_wildcard(path: &str) -> bool {
    path.ends_with("/*")
}

pub async fn is_public_path(path: &str) -> bool {
    let mut segments = path.trim_start_matches('/').split('/');
    let first = segments.next().unwrap_or_default();
    let first = if localization::is_active_locale(first).await {
        segments.next().unwrap_or_default()
    } else {
        first
    };

    !SYSTEM_SEGMENTS.contains(&first) && !first.starts_with("livewire-")
}

pub fn localized_path(locale: &str, segments: &[&str]) -> String {
    let default = localization::default_locale();
    let prefix = if locale == default { "" } else { locale };

    normalize_path(
        &std::iter::once(prefix)
            .chain(segments.iter().copied())
            .filter(|segment| !segment.is_empty())
            .collect::<Vec<_>>()
            .join("/"),
    )
}

pub fn public_path(slug: &Slug) -> String {
    localized_path(&slug.locale, &[&slug.base_path, &slug.slug])
}

pub async fn match_request(origin: &str, raw_path: &str, raw_query: Option<&str>) -> laravel::Result<Option<Matched>> {
    let path = normalize_path(raw_path);

    if !is_public_path(&path).await || path.chars().count() > MAX_PATH_LENGTH {
        return Ok(None);
    }

    let rules = rules().await?;
    let query = raw_query.map(normalize_query).filter(|query| !query.is_empty());

    if let Some(rule) = query
        .as_ref()
        .and_then(|query| rules.exact.get(&format!("{path}?{query}")))
    {
        return Ok(Some(resolved(origin, rule, "", None)));
    }

    if let Some(rule) = rules.exact.get(&path) {
        return Ok(Some(resolved(origin, rule, "", query.as_deref())));
    }

    Ok(rules
        .wildcards
        .iter()
        .find(|(prefix, _)| path.starts_with(&format!("{prefix}/")))
        .map(|(prefix, rule)| resolved(origin, rule, &path[prefix.len()..], query.as_deref())))
}

pub async fn record_hit(id: i64) -> laravel::Result<()> {
    update!(Redirect::query().filter(Redirect::id.eq(id)) {
        hits += 1,
        last_hit_at: Some(laravel::now()),
    })
    .await?;

    Ok(())
}

pub async fn record_not_found(raw_path: &str, referrer: Option<&str>) -> laravel::Result<()> {
    let path = normalize_path(raw_path);

    if !is_public_path(&path).await || path.chars().count() > MAX_PATH_LENGTH {
        return Ok(());
    }

    if count_not_found(&path).await? > 0 {
        return Ok(());
    }

    let referrer = referrer.map(|referrer| referrer.chars().take(MAX_PATH_LENGTH).collect::<String>());
    let created = create!(NotFoundPath {
        path: path.as_str(),
        hits: 1,
        referrer,
        last_seen_at: laravel::now(),
    })
    .await;

    match created {
        Err(error) if db::is_unique_violation(&error) => count_not_found(&path).await.map(|_| ()),
        other => other.map(|_| ()),
    }
}

async fn count_not_found(path: &str) -> laravel::Result<u64> {
    update!(NotFoundPath::query().filter(NotFoundPath::path.eq(path)) {
        hits += 1,
        last_seen_at: laravel::now(),
    })
    .await
}

pub async fn prune_not_found() -> laravel::Result<u64> {
    let cutoff = laravel::now() - NOT_FOUND_DAYS_KEPT.days();

    NotFoundPath::query()
        .filter(NotFoundPath::last_seen_at.lt(cutoff))
        .delete()
        .await
}

pub async fn release(paths: &[String]) -> laravel::Result<()> {
    let Ok(rules) = rules().await else {
        return Ok(());
    };
    let claimed: Vec<&str> = paths
        .iter()
        .filter(|path| {
            rules.exact.contains_key(path.as_str())
                || (is_wildcard(path)
                    && rules
                        .wildcards
                        .iter()
                        .any(|(prefix, _)| prefix == &path[..path.len() - 2]))
        })
        .map(String::as_str)
        .collect();

    if claimed.is_empty() {
        return Ok(());
    }

    Redirect::query().filter(Redirect::from.is_in(claimed)).delete().await?;

    flush().await
}

pub async fn release_prefix(prefix: &str) -> laravel::Result<()> {
    let paths: Vec<String> = localization::active_locale_codes()
        .await?
        .iter()
        .flat_map(|locale| {
            let path = localized_path(locale, &[prefix]);
            [format!("{path}/*"), path]
        })
        .collect();

    release(&paths).await
}

pub async fn save(
    from: &str,
    to: &str,
    status_code: u16,
    origin: RedirectOrigin,
    existing: Option<Redirect>,
) -> laravel::Result<Redirect> {
    if let Some((field, message)) = problems(from, to, existing.as_ref().map(|redirect| redirect.id)).await? {
        return Err(InvalidInput::new().with(field, message).into());
    }

    let from = normalize_from(from);
    let to = normalize_to(to);
    let path = before_query(&from).to_owned();

    db::transaction(async |_| {
        let redirect = match existing {
            Some(mut redirect) => {
                update!(redirect {
                    from: from.as_str(),
                    to: to.as_str(),
                    status_code,
                    origin: origin.as_str(),
                })
                .await?;

                redirect
            }
            None => {
                Redirect::update_or_create(
                    Redirect::from.eq(from.as_str()),
                    create!(Redirect {
                        to: to.as_str(),
                        status_code,
                        origin: origin.as_str(),
                        ..
                    }),
                )
                .await?
            }
        };

        update!(Redirect::query().filter(Redirect::id.ne(redirect.id) & Redirect::to.eq(from.as_str())) {
            to: to.as_str(),
        })
        .await?;

        NotFoundPath::query()
            .filter(NotFoundPath::path.eq(path.as_str()))
            .delete()
            .await?;

        flush().await?;

        Ok(redirect)
    })
    .await
}

pub async fn problems(
    from: &str,
    to: &str,
    ignoring: Option<i64>,
) -> laravel::Result<Option<(&'static str, &'static str)>> {
    let from = normalize_from(from);
    let to = normalize_to(to);
    let path = before_query(&from);

    let problem = if path == "/" || path == "/*" {
        Some(("from", "The homepage cannot be redirected."))
    } else if !is_public_path(path).await {
        Some(("from", "This address belongs to the admin and cannot be redirected."))
    } else if from.chars().count() > MAX_PATH_LENGTH {
        Some(("from", "The old address is too long."))
    } else if !is_valid_target(&to) {
        Some((
            "to",
            "Enter a path starting with / or a full web address starting with https://.",
        ))
    } else if is_wildcard(before_query(&to)) && !is_wildcard(path) {
        Some(("to", "Only an old address ending in /* can send visitors to one."))
    } else if to == from || (from == path && before_query(&to) == path) {
        Some(("to", "The new address is the same as the old one."))
    } else if let Some(id) = ignoring
        && Redirect::query()
            .filter(Redirect::id.ne(id) & Redirect::from.eq(from.as_str()))
            .exists()
            .await?
    {
        Some(("from", "Another redirect already starts from this address."))
    } else if loops_back(&from, &to, ignoring).await? {
        Some(("to", "This would send visitors around in a loop."))
    } else {
        None
    };

    Ok(problem)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CsvRow {
    pub line: usize,
    pub from: String,
    pub to: String,
    pub status: Option<u16>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportSummary {
    pub added: usize,
    pub updated: usize,
    pub skipped: Vec<SkippedRow>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkippedRow {
    pub row: usize,
    pub from: String,
    pub reason: String,
}

const CSV_HEADINGS: [&str; 4] = ["from", "source", "old url", "old address"];

pub fn csv_rows(contents: &str) -> Vec<CsvRow> {
    let contents = contents.strip_prefix('\u{feff}').unwrap_or(contents);
    let first_line = contents.split('\n').next().unwrap_or_default();
    let delimiter = if first_line.matches(';').count() > first_line.matches(',').count() {
        ';'
    } else {
        ','
    };

    contents
        .split("\r\n")
        .flat_map(|chunk| chunk.split(['\r', '\n']))
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty())
        .filter_map(|(index, line)| {
            let cells = csv_cells(line, delimiter);
            let first = cells.first().cloned().unwrap_or_default();

            if index == 0 && CSV_HEADINGS.contains(&first.to_lowercase().as_str()) {
                return None;
            }

            Some(CsvRow {
                line: index + 1,
                from: first,
                to: cells.get(1).cloned().unwrap_or_default(),
                status: cells.get(2).and_then(|status| status.parse().ok()),
            })
        })
        .collect()
}

fn csv_cells(line: &str, delimiter: char) -> Vec<String> {
    let mut cells = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut was_quoted = false;
    let mut characters = line.chars().peekable();

    while let Some(character) = characters.next() {
        if quoted {
            if character != '"' {
                cell.push(character);
            } else if characters.peek() == Some(&'"') {
                characters.next();
                cell.push('"');
            } else {
                quoted = false;
            }
        } else if character == delimiter {
            cells.push(cell.trim().to_owned());
            cell.clear();
            was_quoted = false;
        } else if character == '"' && !was_quoted && cell.trim().is_empty() {
            cell.clear();
            quoted = true;
            was_quoted = true;
        } else {
            cell.push(character);
        }
    }

    cells.push(cell.trim().to_owned());
    cells
}

pub async fn import(rows: Vec<CsvRow>, origin: RedirectOrigin) -> laravel::Result<ImportSummary> {
    db::transaction(async |_| {
        let mut summary = ImportSummary::default();

        for row in rows {
            let problem = if row.from.is_empty() || row.to.is_empty() {
                Some(("from", "Both the old and the new address are needed."))
            } else {
                problems(&row.from, &row.to, None).await?
            };

            if let Some((_, reason)) = problem {
                summary.skipped.push(SkippedRow {
                    row: row.line,
                    from: row.from,
                    reason: localization::t(reason).await,
                });
                continue;
            }

            let exists = Redirect::query()
                .filter(Redirect::from.eq(normalize_from(&row.from)))
                .exists()
                .await?;
            let status = row.status.filter(|status| matches!(status, 301 | 302)).unwrap_or(301);

            save(&row.from, &row.to, status, origin, None).await?;

            if exists {
                summary.updated += 1;
            } else {
                summary.added += 1;
            }
        }

        Ok(summary)
    })
    .await
}

pub trait Movable: HasSlugs + HasPublishing {
    fn has_own_address(&self) -> impl Future<Output = laravel::Result<bool>> + Send;
}

impl Movable for Page {
    async fn has_own_address(&self) -> laravel::Result<bool> {
        Ok(SiteSettings::current().await?.home_page_id().await? != Some(self.id))
    }
}

impl Movable for Record {
    async fn has_own_address(&self) -> laravel::Result<bool> {
        Ok(RecordType::query()
            .find_or_fail(self.record_type_id)
            .await?
            .has_detail_page)
    }
}

pub async fn live_paths<C: Movable>(content: &C) -> laravel::Result<BTreeMap<String, String>> {
    let mut paths = BTreeMap::new();

    if !content.has_own_address().await? {
        return Ok(paths);
    }

    for slug in content.slug_rows().await? {
        if !slug.slug.is_empty() && content.is_live_in_locale(Some(&slug.locale)).await? {
            paths.insert(slug.locale.clone(), public_path(&slug));
        }
    }

    Ok(paths)
}

pub async fn redirect_moved_content<C: Movable>(
    content: &C,
    previous: &BTreeMap<String, String>,
) -> laravel::Result<()> {
    for slug in content.slug_rows().await? {
        follow(previous.get(&slug.locale).map(String::as_str), &public_path(&slug)).await?;
    }

    Ok(())
}

pub async fn redirect_moved_prefix(record_type: &RecordType, previous_prefix: &str) -> laravel::Result<usize> {
    release_prefix(&record_type.slug_prefix).await?;

    let records = Record::query()
        .filter(Record::record_type_id.eq(record_type.id))
        .select_column(Record::id);
    let slug_paths: Vec<String> = Slug::query()
        .filter(Slug::sluggable_type.eq(<Record as Content>::sluggable()) & Slug::sluggable_id.is_in(records))
        .get()
        .await?
        .iter()
        .map(public_path)
        .collect();

    release(&slug_paths).await?;

    let mut added = 0;
    for locale in localization::active_locale_codes().await? {
        let from = localized_path(&locale, &[previous_prefix]);
        let to = localized_path(&locale, &[&record_type.slug_prefix]);

        if record_type.has_detail_page {
            added += usize::from(follow(Some(&format!("{from}/*")), &format!("{to}/*")).await?);
        }

        if record_type.has_index_page {
            added += usize::from(follow(Some(&from), &to).await?);
        }
    }

    Ok(added)
}

async fn follow(from: Option<&str>, to: &str) -> laravel::Result<bool> {
    let Some(from) = from.filter(|from| *from != to) else {
        return Ok(false);
    };

    if problems(from, to, None).await?.is_some() {
        return Ok(false);
    }
    save(from, to, 301, RedirectOrigin::Automatic, None).await?;

    Ok(true)
}

async fn rules() -> laravel::Result<Rules> {
    if let Ok(Some(rules)) = cache::get::<Rules>(CACHE_KEY).await {
        return Ok(rules);
    }

    let mut rules = Rules::default();

    for redirect in Redirect::query().get().await? {
        let rule = Rule {
            id: redirect.id,
            to: redirect.to,
            status: redirect.status_code,
        };

        match redirect.from.strip_suffix("/*") {
            Some(prefix) => rules.wildcards.push((prefix.to_owned(), rule)),
            None => {
                rules.exact.insert(redirect.from, rule);
            }
        }
    }

    rules
        .wildcards
        .sort_by_key(|(prefix, _)| std::cmp::Reverse(prefix.chars().count()));
    cache::put(CACHE_KEY, &rules, 3650.days()).await.ok();

    Ok(rules)
}

fn resolved(origin: &str, rule: &Rule, rest: &str, query: Option<&str>) -> Matched {
    let external = is_external(&rule.to);
    let (base, target_query) = rule
        .to
        .split_once('?')
        .map_or((rule.to.as_str(), None), |(base, query)| (base, Some(query)));
    let base = match base.strip_suffix("/*") {
        Some(prefix) if external => format!("{prefix}{}", encode_path(rest)),
        Some(prefix) => format!("{prefix}{rest}"),
        None => base.to_owned(),
    };
    let url = if external {
        base
    } else {
        format!("{origin}{}", encode_path(&base))
    };
    let url = match target_query.or(query) {
        Some(query) if !query.is_empty() => format!("{url}?{query}"),
        _ => url,
    };

    Matched {
        id: rule.id,
        url,
        status: rule.status,
    }
}

async fn loops_back(from: &str, to: &str, ignoring: Option<i64>) -> laravel::Result<bool> {
    let mut hop = to.to_owned();

    for _ in 0..MAX_HOPS {
        if is_external(&hop) {
            return Ok(false);
        }

        let next = match target_of(&hop, ignoring).await? {
            Some(next) => Some(next),
            None => target_of(before_query(&hop), ignoring).await?,
        };

        match next {
            None => return Ok(false),
            Some(next) if next == from => return Ok(true),
            Some(next) => hop = next,
        }
    }

    Ok(false)
}

async fn target_of(from: &str, ignoring: Option<i64>) -> laravel::Result<Option<String>> {
    Ok(Redirect::query()
        .filter(Redirect::id.ne(ignoring.unwrap_or(0)) & Redirect::from.eq(from))
        .first()
        .await?
        .map(|redirect| redirect.to))
}

fn is_valid_target(to: &str) -> bool {
    if is_external(to) {
        return is_valid_url(to.strip_suffix("/*").unwrap_or(to));
    }

    to.starts_with('/') && !to.starts_with("//")
}

fn is_valid_url(url: &str) -> bool {
    let rest = url.split_once("://").map_or("", |(_, rest)| rest);
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, remainder) = rest.split_at(authority_end);
    let (host, port) = authority
        .rsplit_once(':')
        .map_or((authority, None), |(host, port)| (host, Some(port)));
    let valid_host = !host.is_empty()
        && host.split('.').all(|label| {
            !label.is_empty()
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || character == '-')
        });
    let valid_port =
        port.is_none_or(|port| !port.is_empty() && port.chars().all(|character| character.is_ascii_digit()));

    valid_host && valid_port && remainder.chars().all(|character| character.is_ascii_graphic())
}

fn before_query(value: &str) -> &str {
    value.split_once('?').map_or(value, |(before, _)| before)
}

fn without_authority(path: &str) -> &str {
    let rest = match path.split_once("://") {
        Some((_, rest)) => rest,
        None => match path.strip_prefix("//") {
            Some(rest) => rest,
            None => return path,
        },
    };

    rest.find('/').map_or("", |index| &rest[index..])
}

fn encode_path(path: &str) -> String {
    path.split('/').map(raw_encode).collect::<Vec<_>>().join("/")
}

pub fn raw_encode(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());

    for byte in text.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => encoded.push(byte as char),
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }

    encoded
}

pub fn raw_decode(text: &str) -> String {
    percent_decode(text, false)
}

fn form_decode(text: &str) -> String {
    percent_decode(text, true)
}

fn percent_decode(text: &str, plus_as_space: bool) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;

    while index < bytes.len() {
        let byte = bytes[index];
        let hex = bytes
            .get(index + 1..index + 3)
            .and_then(|pair| std::str::from_utf8(pair).ok())
            .and_then(|pair| u8::from_str_radix(pair, 16).ok());

        match (byte, hex) {
            (b'%', Some(value)) => {
                decoded.push(value);
                index += 3;
            }
            (b'+', _) if plus_as_space => {
                decoded.push(b' ');
                index += 1;
            }
            _ => {
                decoded.push(byte);
                index += 1;
            }
        }
    }

    String::from_utf8_lossy(&decoded).into_owned()
}
