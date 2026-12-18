//! Environment configuration (mirrors the old bot/config.py).
use std::env;

pub struct SiteConfig {
    pub site_id: String,
    pub url: String,
    pub kind: Option<String>,
    pub position: usize,
}

pub fn check_interval() -> u64 {
    env::var("CHECK_INTERVAL").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(5)
}

pub fn dev_mode() -> bool {
    env::var("DEV_MODE").map(|v| v.to_lowercase() == "true").unwrap_or(false)
}

pub fn api_key() -> Option<String> {
    env::var("API_KEY").ok().filter(|v| !v.is_empty())
}

/// Accepts a single URL or an array like `["a", "b"]`, `['a','b']` or `[a, b]`.
pub fn parse_url_array(s: &str) -> Vec<String> {
    let s = s.trim();
    if s.is_empty() {
        return vec![];
    }
    if s.starts_with('[') && s.ends_with(']') {
        let urls: Vec<String> = s[1..s.len() - 1]
            .split(',')
            .map(|p| p.trim().trim_matches(|c| c == '\'' || c == '"').trim().to_string())
            .filter(|p| !p.is_empty())
            .collect();
        if !urls.is_empty() {
            return urls;
        }
    }
    vec![s.to_string()]
}

fn non_empty(key: &str) -> Option<String> {
    env::var(key).ok().filter(|v| !v.is_empty())
}

pub fn load_site_configs() -> Vec<SiteConfig> {
    let mut out = vec![];
    if let Some(url_env) = non_empty("URL") {
        for (i, url) in parse_url_array(&url_env).into_iter().enumerate() {
            let n = i + 1;
            out.push(SiteConfig {
                site_id: format!("site_{n}"),
                url,
                kind: non_empty(&format!("URL_{n}_TYPE")),
                position: n,
            });
        }
    }
    if out.is_empty() {
        let mut n = 1;
        while let Some(url) = non_empty(&format!("URL_{n}")) {
            out.push(SiteConfig {
                site_id: format!("site_{n}"),
                url,
                kind: non_empty(&format!("URL_{n}_TYPE")),
                position: n,
            });
            n += 1;
        }
    }
    out
}
