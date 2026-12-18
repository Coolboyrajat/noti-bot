//! Environment configuration (mirrors the old bot/config.py).
use std::env;

pub struct SiteConfig {
    pub site_id: String,
    pub url: String,
    pub kind: Option<String>,
    pub position: usize,
    /// CSS selectors to read numbers from (merged, in document order).
    pub selectors: Vec<String>,
    /// Where notifications go: "telegram" and/or "discord".
    pub channels: Vec<String>,
}

/// Built-in selectors for known sites. A site can need more than one selector
/// at once (numbers are rendered under different classes on the same page).
fn default_selectors(url: &str) -> Vec<String> {
    if url.contains("esimplus.me") {
        return vec![
            r#"[class*="_numberInfo"] span"#.into(),
            r#"[class*="_number"]:not([class*="_numberInfo"])"#.into(),
        ];
    }
    vec![]
}

/// `URL_n_SELECTORS` / `URL_SELECTORS`: selectors separated by `||`.
fn selectors_for(n: usize, url: &str) -> Vec<String> {
    let custom = non_empty(&format!("URL_{n}_SELECTORS")).or_else(|| if n == 1 { non_empty("URL_SELECTORS") } else { None });
    match custom {
        Some(v) => v.split("||").map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect(),
        None => default_selectors(url),
    }
}

/// Parse `telegram`, `discord`, `telegram,discord`, `both`/`all`; unknown names are ignored.
pub fn parse_channels(v: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for p in v.split(|c: char| c == ',' || c == '+' || c.is_whitespace()).map(|p| p.trim().to_lowercase()) {
        let names: &[&str] = match p.as_str() {
            "telegram" | "tg" => &["telegram"],
            "discord" => &["discord"],
            "both" | "all" => &["telegram", "discord"],
            _ => &[],
        };
        for n in names {
            if !out.iter().any(|o| o == n) {
                out.push(n.to_string());
            }
        }
    }
    out
}

/// Channels for site `n`: `URL_n_CHANNELS`, else `NOTIFY_CHANNELS`, else every
/// channel that has credentials configured (Telegram if no credentials at all).
fn channels_for(n: usize) -> Vec<String> {
    for key in [format!("URL_{n}_CHANNELS"), "NOTIFY_CHANNELS".to_string()] {
        if let Some(v) = non_empty(&key) {
            let c = parse_channels(&v);
            if c.is_empty() {
                eprintln!("[WARN] {key}={v:?} has no valid channel (use telegram, discord or both)");
            } else {
                return c;
            }
        }
    }
    let mut c = vec![];
    if non_empty("TELEGRAM_BOT_TOKEN").is_some() {
        c.push("telegram".to_string());
    }
    if discord_webhook().is_some() {
        c.push("discord".to_string());
    }
    if c.is_empty() {
        c.push("telegram".to_string());
    }
    c
}

pub fn discord_webhook() -> Option<String> {
    non_empty("DISCORD_WEBHOOK_URL")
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
                selectors: selectors_for(n, &url),
                channels: channels_for(n),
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
                selectors: selectors_for(n, &url),
                channels: channels_for(n),
                url,
                kind: non_empty(&format!("URL_{n}_TYPE")),
                position: n,
            });
            n += 1;
        }
    }
    out
}
