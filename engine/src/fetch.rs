//! Page fetching with retries.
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

/// Fetch page text; "" after retries are exhausted.
pub async fn fetch_url_content(c: &reqwest::Client, url: &str) -> String {
    for attempt in 0..MAX_RETRIES {
        let res = c
            .get(url)
            .header("User-Agent", UA)
            .header("Accept-Language", "en-US,en;q=0.9")
            .header("Accept", "text/html, application/xhtml+xml, application/xml, application/json")
            .header("Range", "bytes=0-60000")
            .send()
            .await;
        match res {
            Ok(r) => {
                let status = r.status();
                match r.text().await {
                    Ok(t) if status.is_success() => {
                        crate::debug(&format!("[FETCH] {url} -> OK (HTTP {}, {} bytes)", status.as_u16(), t.len()));
                        return t;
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
    String::new()
}
