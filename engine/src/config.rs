//! Environment configuration.
use std::env;

/// Where a notification goes. Derived from which credentials are present.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Channels {
    pub telegram: bool,
    pub discord: bool,
}

pub struct SiteConfig {
    pub site_id: String,
    pub url: String,
    pub kind: Option<String>,
    /// CSS selectors to read numbers from (merged, in document order).
    pub selectors: Vec<String>,
    pub channels: Channels,
}

#[derive(Clone)]
pub struct TelegramConfig {
    pub token: String,
    pub chat_id: String,
}

/// Telegram is on when both `TELEGRAM_BOT_TOKEN` and `CHAT_ID` are set.
pub fn telegram() -> Option<TelegramConfig> {
    Some(TelegramConfig { token: non_empty("TELEGRAM_BOT_TOKEN")?, chat_id: non_empty("CHAT_ID")? })
}

/// Discord is on when `DISCORD_WEBHOOK_URL` is set.
pub fn discord_webhook() -> Option<String> {
    non_empty("DISCORD_WEBHOOK_URL")
}

/// Channels with credentials, i.e. what notifications go to by default.
pub fn available_channels() -> Channels {
    Channels { telegram: telegram().is_some(), discord: discord_webhook().is_some() }
}

pub fn single_mode() -> bool {
    flag("SINGLE_MODE")
}

pub fn dev_mode() -> bool {
    flag("DEV_MODE")
}

/// Seconds between checks (decimals allowed, minimum 0.5).
pub fn check_interval() -> f64 {
    env::var("CHECK_INTERVAL").ok().and_then(|v| v.trim().parse::<f64>().ok()).unwrap_or(5.0).max(0.5)
}

pub fn api_key() -> Option<String> {
    non_empty("API_KEY")
}

/// Load `config_file.env` (KEY=VALUE lines) without overriding real environment variables.
pub fn load_env_file() {
    let Ok(text) = std::fs::read_to_string("config_file.env") else { return };
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        if let Some((k, v)) = line.split_once('=') {
            let k = k.trim();
            if env::var_os(k).is_none() {
                env::set_var(k, v.trim().trim_matches(|c| c == '"' || c == '\''));
            }
        }
    }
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
pub fn parse_channels(v: &str) -> Channels {
    let mut out = Channels::default();
    for p in v.split(|c: char| c == ',' || c == '+' || c.is_whitespace()).map(|p| p.trim().to_lowercase()) {
        match p.as_str() {
            "telegram" | "tg" => out.telegram = true,
            "discord" => out.discord = true,
            "both" | "all" => {
                out.telegram = true;
                out.discord = true;
            }
            _ => {}
        }
    }
    out
}

/// Channels for site `n`: every channel with credentials, optionally narrowed
/// by `URL_n_NOTIFICATION` (`telegram`, `discord` or `both`).
fn channels_for(n: usize) -> Channels {
    let available = available_channels();
    let key = format!("URL_{n}_NOTIFICATION");
    let Some(v) = non_empty(&key) else { return available };
    let want = parse_channels(&v);
    if want == Channels::default() {
        eprintln!("[WARN] {key}={v:?} has no valid channel (use telegram, discord or both)");
        return available;
    }
    if (want.telegram && !available.telegram) || (want.discord && !available.discord) {
        eprintln!("[WARN] {key}={v:?} names a channel whose credentials are not set; it is skipped");
    }
    Channels { telegram: want.telegram && available.telegram, discord: want.discord && available.discord }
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

fn flag(key: &str) -> bool {
    env::var(key).map(|v| v.trim().eq_ignore_ascii_case("true")).unwrap_or(false)
}

fn non_empty(key: &str) -> Option<String> {
    env::var(key).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

/// Sites from `URL` (one URL or an array), else from `URL_1`, `URL_2`, ...
pub fn load_site_configs() -> Vec<SiteConfig> {
    let mut urls = non_empty("URL").map(|u| parse_url_array(&u)).unwrap_or_default();
    if urls.is_empty() {
        let mut n = 1;
        while let Some(u) = non_empty(&format!("URL_{n}")) {
            urls.push(u);
            n += 1;
        }
    }
    urls.into_iter()
        .enumerate()
        .map(|(i, url)| {
            let n = i + 1;
            SiteConfig {
                site_id: format!("site_{n}"),
                selectors: selectors_for(n, &url),
                channels: channels_for(n),
                kind: non_empty(&format!("URL_{n}_TYPE")),
                url,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_arrays() {
        assert_eq!(parse_url_array("https://a.com"), vec!["https://a.com"]);
        assert_eq!(parse_url_array(r#"["https://a.com", 'https://b.com']"#), vec!["https://a.com", "https://b.com"]);
    }

    #[test]
    fn channel_names() {
        assert_eq!(parse_channels("discord"), Channels { telegram: false, discord: true });
        assert_eq!(parse_channels("tg, discord"), Channels { telegram: true, discord: true });
        assert_eq!(parse_channels("nope"), Channels::default());
    }
}
