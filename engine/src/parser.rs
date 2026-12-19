//! Number extraction: configured CSS selectors, otherwise the default number-list selectors,
//! otherwise every phone-number-looking text outside received messages (or in a JSON response).
use crate::fetch::fetch_url_content;
use scraper::{Html, Selector};
use serde_json::Value;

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

/// Selectors tried, in this order, when none are configured: the first one that finds numbers wins.
/// They target the number lists of common SMS-number sites, so the bot reads the list of numbers
/// and not the numbers that appear inside messages.
const DEFAULT_SELECTORS: [&str; 5] = [
    r#"[class*="_numberInfo"] span"#,
    r#"[class*="_number"]:not([class*="_numberInfo"])"#,
    r#"[class*="styles_number__"]"#,
    ".numbutton",
    ".card-title",
];

/// Every text on the page that is exactly a phone number, in document order. Text inside received
/// messages (`<article>`) is skipped: it changes with every SMS and is not a new number.
fn scan(doc: &Html) -> Vec<String> {
    let mut out = vec![];
    for node in doc.root_element().descendants() {
        let Some(t) = node.value().as_text() else { continue };
        let skipped = node.ancestors().filter_map(|a| a.value().as_element()).any(|e| matches!(e.name(), "article" | "script" | "style" | "noscript"));
        if !skipped && is_phone(t) {
            push_unique(&mut out, t.trim().to_string());
        }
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
        let found = DEFAULT_SELECTORS.iter().map(|sel| select(&doc, sel)).find(|n| !n.is_empty());
        return found.unwrap_or_else(|| scan(&doc));
    }
    // Configured selectors are combined, so every matching element is returned once, in document order.
    select(&doc, &selectors.join(", "))
}

/// Fetch `url` and return its numbers, in page order; `None` when there are none.
pub async fn parse_website(c: &reqwest::Client, url: &str, selectors: &[String]) -> Option<Vec<String>> {
    let page = fetch_url_content(c, url).await;
    let nums = extract(&page, selectors);
    (!nums.is_empty()).then_some(nums)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phone_detection() {
        assert!(is_phone("+1 573-847-7131"));
        assert!(is_phone("447911123456"));
        assert!(!is_phone("2026-12-19"));
        assert!(!is_phone("2 hours ago"));
        assert!(!is_phone("12345"));
    }

    #[test]
    fn auto_detects_numbers_without_selectors() {
        let html = "<p>Updated 2026-12-19</p><div>+44 7911 000001</div><div>added 2 hours ago</div><div>+44 7911 000001</div><div>+34 612 345 678</div>";
        assert_eq!(extract(html, &[]), vec!["+44 7911 000001", "+34 612 345 678"]);
    }

    #[test]
    fn default_selectors_ignore_message_feed() {
        // Live SMS feed first (changes with every message), then the number list.
        let html = r#"<article><header><div>+1 833-833-1107</div><div>3 minutes ago</div></header><div>code 538135</div></article>
            <div class="x_numberInfo"><span>+44 7520 686584</span></div><div class="x_numberInfo"><span>+1 939-315-0868</span></div>"#;
        assert_eq!(extract(html, &[]), vec!["+44 7520 686584", "+1 939-315-0868"]);
    }

    #[test]
    fn generic_scan_skips_messages() {
        let html = "<article><div>+1 833-833-1107</div></article><div>+34 612 345 678</div>";
        assert_eq!(extract(html, &[]), vec!["+34 612 345 678"]);
    }

    #[test]
    fn selector_finds_number_inside_card_text() {
        let html = r#"<div class="a_info"><span>Messages</span><span>2 hours ago</span><span>+1 573-847-7131</span></div>"#;
        assert_eq!(extract(html, &[r#"[class*="_info"] span"#.to_string()]), vec!["+1 573-847-7131"]);
    }

    #[test]
    fn number_split_over_nodes() {
        assert_eq!(extract("<p class=n><b>+44</b> <i>7911123456</i></p>", &[".n".to_string()]).len(), 1);
    }

    #[test]
    fn json_response() {
        let body = r#"[{"number":"+44 7911 123456","age":"2h"},{"number":"+1 573-847-7131"}]"#;
        assert_eq!(extract(body, &[]), vec!["+44 7911 123456", "+1 573-847-7131"]);
    }
}
