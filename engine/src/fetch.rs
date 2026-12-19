//! Page fetching: conditional requests, change detection by body hash, and back-off when blocked.
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::time::{Duration, Instant};

const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36";
const MAX_BACKOFF: Duration = Duration::from_secs(60);

pub fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .connect_timeout(Duration::from_secs(10))
        .tcp_nodelay(true)
        .build()
        .expect("http client")
}

/// What we remember about one site between checks.
#[derive(Default)]
pub struct PageState {
    etag: Option<String>,
    last_modified: Option<String>,
    /// Hash of the last body that produced numbers; the same body is not parsed again.
    pub hash: Option<u64>,
    blocked_level: u32,
    blocked_until: Option<Instant>,
}

impl PageState {
    /// How long to wait before the next request because the site blocked us.
    pub fn backoff_remaining(&self) -> Duration {
        self.blocked_until.map(|t| t.saturating_duration_since(Instant::now())).unwrap_or_default()
    }

    /// Forget the validators so the next response is parsed from scratch.
    pub fn reset_validators(&mut self) {
        self.etag = None;
        self.last_modified = None;
        self.hash = None;
    }

    fn block(&mut self, retry_after: Option<Duration>, interval: Duration) {
        self.blocked_level = (self.blocked_level + 1).min(6);
        let delay = retry_after.unwrap_or_else(|| interval * 2u32.pow(self.blocked_level)).min(MAX_BACKOFF);
        self.blocked_until = Some(Instant::now() + delay);
    }

    fn ok(&mut self) {
        self.blocked_level = 0;
        self.blocked_until = None;
    }
}

pub enum Fetch {
    Body { text: String, hash: u64 },
    NotModified,
    Blocked,
    Failed,
}

/// GET `url`. A 403/429/503 is treated as a block: no immediate retry, the caller waits (growing delay).
pub async fn fetch(c: &reqwest::Client, url: &str, st: &mut PageState, interval: Duration) -> Fetch {
    for attempt in 0..2 {
        let mut req = c
            .get(url)
            .header("User-Agent", UA)
            .header("Accept-Language", "en-US,en;q=0.9")
            .header("Accept", "text/html, application/xhtml+xml, application/xml, application/json");
        if let Some(e) = &st.etag {
            req = req.header("If-None-Match", e);
        }
        if let Some(m) = &st.last_modified {
            req = req.header("If-Modified-Since", m);
        }
        match req.send().await {
            Ok(r) => {
                let status = r.status();
                if status.as_u16() == 304 {
                    st.ok();
                    return Fetch::NotModified;
                }
                if matches!(status.as_u16(), 403 | 429 | 503) {
                    let retry_after = r
                        .headers()
                        .get("retry-after")
                        .and_then(|v| v.to_str().ok())
                        .and_then(|v| v.parse::<u64>().ok())
                        .map(Duration::from_secs);
                    st.block(retry_after, interval);
                    eprintln!("[FETCH] {url} -> HTTP {} (blocked), backing off {:?}", status.as_u16(), st.backoff_remaining());
                    return Fetch::Blocked;
                }
                if !status.is_success() {
                    crate::debug(&format!("{url} -> HTTP {}", status.as_u16()));
                    return Fetch::Failed;
                }
                let header = |n: &str| r.headers().get(n).and_then(|v| v.to_str().ok()).map(String::from);
                let (etag, last_modified) = (header("etag"), header("last-modified"));
                match r.text().await {
                    Ok(text) => {
                        st.ok();
                        st.etag = etag;
                        st.last_modified = last_modified;
                        let mut h = DefaultHasher::new();
                        text.hash(&mut h);
                        return Fetch::Body { text, hash: h.finish() };
                    }
                    Err(e) => crate::debug(&format!("body read failed for {url}: {e}")),
                }
            }
            Err(e) => crate::debug(&format!("request failed for {url}: {e}")),
        }
        if attempt == 0 {
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    }
    Fetch::Failed
}
