//! Network access: page fetching with retries and the site's JSON API.
use crate::config::{api_key, parse_url_array};
use serde_json::Value;
use std::time::Duration;

const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36";
const MAX_RETRIES: u32 = 3;
const RETRY_DELAY: Duration = Duration::from_secs(1);

pub fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .connect_timeout(Duration::from_secs(10))
        .build()
        .expect("http client")
}

/// Fetch page text; "" after retries are exhausted.
pub async fn fetch_url_content(c: &reqwest::Client, url: &str) -> String {
    if url.is_empty() {
        return String::new();
    }
    for attempt in 0..MAX_RETRIES {
        let res = c
            .get(url)
            .header("User-Agent", UA)
            .header("Accept-Language", "en-US,en;q=0.9")
            .header("Accept", "text/html, application/xhtml+xml, application/xml")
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
                        if status.as_u16() == 403 { "BLOCKED by Cloudflare" } else { "error" },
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

pub struct ApiClient {
    c: reqwest::Client,
    base_url: String,
    json_api_url: String,
}

impl ApiClient {
    pub fn new(c: reqwest::Client, url: &str) -> Self {
        let first = parse_url_array(url).into_iter().next().unwrap_or_default();
        let base = if first.contains("www.") { first.replace("www.", "static.") } else { first };
        let json_api_url = base.clone();
        let base_url = if !base.is_empty() && !base.ends_with("/api") { format!("{base}/api") } else { base };
        ApiClient { c, base_url, json_api_url }
    }

    async fn request(&self, endpoint: &str, params: Vec<(String, String)>) -> Option<Value> {
        let mut params = params;
        if let Some(k) = api_key() {
            params.push(("apikey".into(), k));
        }
        let r = self.c.get(format!("{}/{endpoint}", self.base_url)).query(&params).send().await.ok()?;
        r.error_for_status().ok()?.json().await.ok()
    }

    async fn get_numbers(&self, country: Option<i64>) -> Option<Value> {
        let mut p = vec![("lang".to_string(), "en".to_string())];
        if let Some(c) = country {
            p.push(("country".into(), c.to_string()));
        }
        self.request("getFreeList", p).await
    }

    pub async fn active_numbers(&self) -> Vec<String> {
        let mut out = vec![];
        let Some(resp) = self.get_numbers(None).await else { return out };
        let Some(countries) = resp.get("countries").and_then(|v| v.as_array()) else { return out };
        for ci in countries {
            let Some(code) = ci.get("country").and_then(|v| v.as_i64().or_else(|| v.as_str()?.parse().ok())) else {
                continue;
            };
            let Some(cr) = self.get_numbers(Some(code)).await else { continue };
            if let Some(nums) = cr.get("numbers").and_then(|v| v.as_object()) {
                for (number, d) in nums {
                    if !d.get("is_archive").and_then(|v| v.as_bool()).unwrap_or(true) {
                        out.push(
                            d.get("full_number").and_then(|v| v.as_str()).map(String::from)
                                .unwrap_or_else(|| format!("+{number}")),
                        );
                    }
                }
            }
        }
        out
    }

    pub async fn json_numbers(&self) -> Vec<String> {
        let ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        let r = self.c.get(format!("{}/latest.json", self.json_api_url)).query(&[("z", ms.to_string())]).send().await;
        let Ok(r) = r else { return vec![] };
        let Ok(r) = r.error_for_status() else { return vec![] };
        let Ok(Value::Array(items)) = r.json::<Value>().await else { return vec![] };
        items
            .iter()
            .filter_map(|i| i.get("number"))
            .map(|n| n.as_str().map(String::from).unwrap_or_else(|| n.to_string()))
            .collect()
    }
}
