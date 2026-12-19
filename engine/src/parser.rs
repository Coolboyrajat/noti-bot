//! Number extraction that works on any page: configured CSS selectors, otherwise every
//! phone-number-looking text on the page (or in a JSON response).
use crate::countries::{clean_number, flag_url};
use crate::fetch::{fetch, Fetch, PageState};
use scraper::{Html, Selector};
use serde_json::Value;
use std::time::Duration;

pub type Parsed = (Vec<String>, Option<String>);

pub enum Outcome {
    Found(Parsed),
    /// Same page as last time: nothing to parse, nothing changed.
    Unchanged,
    Nothing,
}

fn digits(s: &str) -> usize {
    s.chars().filter(char::is_ascii_digit).count()
}

/// Whole text is a phone number: `+` then digits/spaces/dashes/parentheses, or a bare 10-15 digit run.
/// (Dates, prices and "2 hours ago" don't match.)
fn is_phone(text: &str) -> bool {
    let t = text.trim();
    let ok_chars = |s: &str| s.chars().all(|c| c.is_ascii_digit() || matches!(c, ' ' | '-' | '(' | ')'));
    match t.strip_prefix('+') {
        Some(rest) => ok_chars(rest) && (7..=15).contains(&digits(rest)),
        None => t.chars().all(|c| c.is_ascii_digit()) && (10..=15).contains(&t.len()),
    }
}

/// Phone number at the start of `text` (from its first `+` if any): `+1 573-847-7131 New` gives `+1 573-847-7131`.
fn extract_number(text: &str) -> Option<String> {
    let t = text.trim();
    let s = t.find('+').map_or(t, |i| &t[i..]);
    let out: String = s
        .char_indices()
        .take_while(|&(i, c)| (i == 0 && c == '+') || c.is_ascii_digit() || matches!(c, ' ' | '-' | '(' | ')'))
        .map(|(_, c)| c)
        .collect();
    (7..=15).contains(&digits(&out)).then(|| out.trim().to_string())
}

fn push_unique(out: &mut Vec<String>, n: String) {
    if !out.contains(&n) {
        out.push(n);
    }
}

/// Numbers inside elements matched by the configured selectors, in document order.
fn select(doc: &Html, selector: &str) -> Vec<String> {
    let Ok(sel) = Selector::parse(selector) else {
        eprintln!("[WARN] invalid CSS selector: {selector}");
        return vec![];
    };
    let mut out = vec![];
    for e in doc.select(&sel) {
        // A number in one text node, else one split over several nodes (`+44` `7911 123456`).
        let found = e.text().find_map(extract_number).or_else(|| extract_number(&e.text().map(str::trim).collect::<Vec<_>>().concat()));
        if let Some(n) = found {
            push_unique(&mut out, n);
        }
    }
    out
}

/// Every text on the page that is exactly a phone number, in document order.
fn scan(doc: &Html) -> Vec<String> {
    let mut out = vec![];
    for t in doc.root_element().text().filter(|t| is_phone(t)) {
        push_unique(&mut out, t.trim().to_string());
    }
    out
}

fn walk_json(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(s) if is_phone(s) => push_unique(out, s.trim().to_string()),
        Value::Number(n) if is_phone(&n.to_string()) => push_unique(out, n.to_string()),
        Value::Array(a) => a.iter().for_each(|x| walk_json(x, out)),
        Value::Object(o) => o.values().for_each(|x| walk_json(x, out)),
        _ => {}
    }
}

fn extract(body: &str, selectors: &[String]) -> Vec<String> {
    let t = body.trim_start();
    if t.starts_with('[') || t.starts_with('{') {
        if let Ok(v) = serde_json::from_str::<Value>(t) {
            let mut out = vec![];
            walk_json(&v, &mut out);
            return out;
        }
    }
    let doc = Html::parse_document(body);
    if selectors.is_empty() {
        return scan(&doc);
    }
    // Configured selectors are combined, so every matching element is returned once, in document order.
    select(&doc, &selectors.join(", "))
}

pub async fn parse_website(c: &reqwest::Client, st: &mut PageState, url: &str, selectors: &[String], interval: Duration) -> Outcome {
    match fetch(c, url, st, interval).await {
        Fetch::NotModified => Outcome::Unchanged,
        Fetch::Blocked | Fetch::Failed => Outcome::Nothing,
        Fetch::Body { text, hash } => {
            if st.hash == Some(hash) {
                return Outcome::Unchanged;
            }
            let nums = extract(&text, selectors);
            match nums.first().map(|n| flag_url(&clean_number(n))) {
                Some(flag) => {
                    st.hash = Some(hash);
                    Outcome::Found((nums, flag))
                }
                None => {
                    st.reset_validators();
                    Outcome::Nothing
                }
            }
        }
    }
}
