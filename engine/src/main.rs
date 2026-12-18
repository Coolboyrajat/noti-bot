//! noti-engine: website monitoring core.
//!
//! Protocol (JSON lines):
//!   stdout -> {"event":"ready","sites":[...]} once, then {"event":"notify","data":{...}}
//!   stdin  <- {"cmd":"set_enabled","site_id":"site_1","enabled":false}
//! Logs go to stderr.
mod config;
mod discord;
mod countries;
mod fetch;
mod parser;
mod site;

use futures::future::join_all;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::Mutex;

pub fn debug(msg: &str) {
    if config::dev_mode() {
        eprintln!("[DEBUG] {msg}");
    }
}

fn emit(v: Value) {
    println!("{v}");
}

type Shared = Arc<Mutex<site::Site>>;

async fn check_site(
    s: Shared,
    c: reqwest::Client,
    cache: Arc<Mutex<parser::StrategyCache>>,
    failures: Arc<Mutex<u32>>,
) {
    let (enabled, url, selectors) = {
        let g = s.lock().await;
        (g.enabled, g.url.clone(), g.selectors.clone())
    };
    if !enabled || url.is_empty() {
        return;
    }
    match parser::parse_website(&c, &cache, &url, &selectors).await {
        Some((nums, flag)) => {
            *failures.lock().await = 0;
            let mut g = s.lock().await;
            if g.process_update(nums, flag) {
                g.save();
                let data = g.notification();
                emit(json!({"event": "notify", "data": data}));
                discord::spawn_notify(c.clone(), data);
            }
        }
        None => {
            let mut f = failures.lock().await;
            *f += 1;
            debug(&format!("no data from {url} (consecutive failures: {f})"));
        }
    }
}

#[tokio::main]
async fn main() {
    let saved = site::read_file();
    let sites: Vec<Shared> = config::load_site_configs()
        .into_iter()
        .map(|c| {
            let mut s = site::Site::new(c.site_id, c.url, c.kind, c.position, c.selectors, c.channels);
            s.load(&saved);
            Arc::new(Mutex::new(s))
        })
        .collect();

    let mut described = vec![];
    for s in &sites {
        described.push(s.lock().await.describe());
    }
    emit(json!({"event": "ready", "sites": described}));

    // Commands from the Python bot.
    let cmd_sites = sites.clone();
    tokio::spawn(async move {
        let mut lines = BufReader::new(tokio::io::stdin()).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
            if v["cmd"] == "set_enabled" {
                for s in &cmd_sites {
                    let mut g = s.lock().await;
                    if Some(g.site_id.as_str()) == v["site_id"].as_str() {
                        g.enabled = v["enabled"].as_bool().unwrap_or(g.enabled);
                    }
                }
            }
        }
        // stdin closed: parent is gone.
        std::process::exit(0);
    });

    let client = fetch::client();
    let cache = Arc::new(Mutex::new(parser::StrategyCache::default()));
    let failures: Vec<Arc<Mutex<u32>>> = sites.iter().map(|_| Arc::new(Mutex::new(0))).collect();
    let interval = Duration::from_secs(config::check_interval());

    loop {
        join_all(sites.iter().zip(&failures).map(|(s, f)| {
            check_site(s.clone(), client.clone(), cache.clone(), f.clone())
        }))
        .await;
        tokio::time::sleep(interval).await;
    }
}
