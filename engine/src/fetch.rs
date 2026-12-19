//! Page fetching with retries and conditional requests.
use std::time::Duration;

const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36";
const MAX_RETRIES: u32 = 3;
const RETRY_DELAY: Duration = Duration::from_secs(1);

pub fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .connect_timeout(Duration::from_secs(10))
        .tcp_nodelay(true)
        .build()
        .expect("http client")
}

/// Cache validators the server sent last time, so it can answer "304 Not Modified" without a body.
#[derive(Default)]
pub struct Validators {
    etag: Option<String>,
    modified: Option<String>,
}

pub enum Page {
    /// Server confirmed nothing changed (HTTP 304).
    Unchanged,
    Body(String),
    /// Every retry failed.
    Failed,
}

/// Fetch the page, asking the server to skip the body when it has not changed.
pub async fn fetch_url_content(c: &reqwest::Client, url: &str, v: &mut Validators) -> Page {
    for attempt in 0..MAX_RETRIES {
        let mut req = c
            .get(url)
            .header("User-Agent", UA)
            .header("Accept-Language", "en-US,en;q=0.9")
            .header("Accept", "text/html, application/xhtml+xml, application/xml, application/json")
            .header("Range", "bytes=0-60000");
        if let Some(e) = &v.etag {
            req = req.header("If-None-Match", e);
        }
        if let Some(m) = &v.modified {
            req = req.header("If-Modified-Since", m);
        }
        let res = req.send().await;
        match res {
            Ok(r) => {
                let status = r.status();
                if status == reqwest::StatusCode::NOT_MODIFIED {
                    crate::debug(&format!("[FETCH] {url} -> not modified"));
                    return Page::Unchanged;
                }
                let header = |name| r.headers().get(name).and_then(|h| h.to_str().ok()).map(str::to_owned);
                let (etag, modified) = (header("etag"), header("last-modified"));
                match r.text().await {
                    Ok(t) if status.is_success() => {
                        crate::debug(&format!("[FETCH] {url} -> OK (HTTP {}, {} bytes)", status.as_u16(), t.len()));
                        (v.etag, v.modified) = (etag, modified);
                        return Page::Body(t);
                    }
                    Ok(_) => eprintln!(
                        "[FETCH] {url} -> {} (HTTP {}), retry {}/{MAX_RETRIES}",
                        if status.as_u16() == 403 { "BLOCKED" } else { "error" },
                        status.as_u16(),
                        attempt + 1
                    ),
                    Err(e) => crate::debug(&format!("body read failed for {url}: {e}")),
                }
            }
            Err(e) => crate::debug(&format!("request failed for {url} ({}/{MAX_RETRIES}): {e}", attempt + 1)),
        }
        if attempt + 1 < MAX_RETRIES {
            tokio::time::sleep(RETRY_DELAY).await;
        }
    }
    Page::Failed
}
