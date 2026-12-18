//! Multi-strategy number extraction with a per-domain strategy cache.
use crate::countries::{clean_number, flag_url};
use crate::fetch::{fetch_url_content, ApiClient};
use scraper::{Html, Selector};
use std::collections::HashMap;

const SELECTORS: [&str; 7] = [
    r#"[class*="_numberInfo"] span"#,
    r#"[class*="_number"]:not([class*="_numberInfo"])"#,
    r#"[class*="styles_number__"]"#,
    ".numbutton",
    ".card-title",
    ".latest-added__title a",
    ".styles_number__jQoac",
];

pub type Parsed = (Vec<String>, Option<String>);

#[derive(Clone)]
enum Strategy {
    Html(String),
    Json,
    ApiKeys,
}

#[derive(Default)]
pub struct StrategyCache {
    strategies: HashMap<String, Strategy>,
    failures: HashMap<String, u32>,
}

fn domain(url: &str) -> String {
    url.rsplit("//").next().unwrap_or("").split('/').next().unwrap_or("").replace("www.", "")
}

impl StrategyCache {
    fn get(&mut self, url: &str) -> Option<Strategy> {
        let d = domain(url);
        if *self.failures.get(&d).unwrap_or(&0) > 3 {
            self.strategies.remove(&d);
            self.failures.insert(d, 0);
            return None;
        }
        self.strategies.get(&d).cloned()
    }
    fn save(&mut self, url: &str, s: Strategy) {
        let d = domain(url);
        self.failures.insert(d.clone(), 0);
        self.strategies.insert(d, s);
    }
    fn fail(&mut self, url: &str) {
        *self.failures.entry(domain(url)).or_insert(0) += 1;
    }
}

fn select(html: &str, selector: &str) -> Vec<String> {
    let doc = Html::parse_document(html);
    let Ok(sel) = Selector::parse(selector) else { return vec![] };
    doc.select(&sel)
        .map(|e| e.text().map(str::trim).collect::<Vec<_>>().concat())
        .collect()
}

fn finish(nums: Vec<String>) -> Option<Parsed> {
    let first = nums.first()?;
    let flag = flag_url(&clean_number(first));
    Some((nums, flag))
}

pub async fn parse_website(
    c: &reqwest::Client,
    cache: &tokio::sync::Mutex<StrategyCache>,
    url: &str,
    selectors: &[String],
) -> Option<Parsed> {
    // Configured selectors are combined into one CSS selector list, so every
    // matching element is returned once, in document order.
    if !selectors.is_empty() {
        let page = fetch_url_content(c, url).await;
        if !page.is_empty() {
            if let Some(r) = finish(select(&page, &selectors.join(", "))) {
                return Some(r);
            }
        }
        let api = ApiClient::new(c.clone(), url);
        if let Some(r) = finish(api.json_numbers().await) {
            return Some(r);
        }
        if let Some(r) = finish(api.active_numbers().await) {
            return Some(r);
        }
        cache.lock().await.fail(url);
        return None;
    }
    let cached = cache.lock().await.get(url);
    match cached {
        Some(Strategy::Html(sel)) => {
            let page = fetch_url_content(c, url).await;
            if !page.is_empty() {
                let n = select(&page, &sel);
                if !n.is_empty() {
                    return finish(n);
                }
            }
        }
        Some(Strategy::Json) => {
            let n = ApiClient::new(c.clone(), url).json_numbers().await;
            if let Some(r) = finish(n) {
                return Some(r);
            }
        }
        Some(Strategy::ApiKeys) => {
            let n = ApiClient::new(c.clone(), url).active_numbers().await;
            if let Some(r) = finish(n) {
                return Some(r);
            }
        }
        None => {}
    }

    // Strategy 1: HTML selectors
    let page = fetch_url_content(c, url).await;
    if !page.is_empty() {
        for sel in SELECTORS {
            let n = select(&page, sel);
            if !n.is_empty() {
                cache.lock().await.save(url, Strategy::Html(sel.to_string()));
                return finish(n);
            }
        }
    }
    // Strategy 2: JSON endpoint
    let api = ApiClient::new(c.clone(), url);
    let n = api.json_numbers().await;
    if !n.is_empty() {
        cache.lock().await.save(url, Strategy::Json);
        return finish(n);
    }
    // Strategy 3: API key endpoints
    let n = api.active_numbers().await;
    if !n.is_empty() {
        cache.lock().await.save(url, Strategy::ApiKeys);
        return finish(n);
    }
    cache.lock().await.fail(url);
    None
}
