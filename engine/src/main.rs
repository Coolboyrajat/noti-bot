//! noti-bot: watches websites for new phone numbers and notifies Telegram and/or
//! Discord the moment they appear. Channels are chosen by the credentials present:
//! TELEGRAM_BOT_TOKEN + CHAT_ID, DISCORD_WEBHOOK_URL, or both.
mod bot;
mod config;
mod countries;
mod discord;
mod fetch;
mod names;
mod parser;
mod site;
mod telegram;

use site::{Notice, Shared};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub fn debug(msg: &str) {
    if config::dev_mode() {
        eprintln!("[DEBUG] {msg}");
    }
}

/// Sends a notice to every channel it selects, all at once, without blocking the checker.
struct Notifier {
    client: reqwest::Client,
    discord: Option<String>,
    telegram: Option<Arc<bot::Bot>>,
}

impl Notifier {
    fn dispatch(&self, n: Notice) {
        if let (true, Some(hook)) = (n.channels.discord, self.discord.clone()) {
            let (c, n) = (self.client.clone(), n.clone());
            tokio::spawn(async move { discord::send(&c, &hook, &n).await });
        }
        if let (true, Some(bot)) = (n.channels.telegram, self.telegram.clone()) {
            tokio::spawn(async move { bot.notify(&n).await });
        }
    }
}

fn hash_of(page: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    page.hash(&mut h);
    h.finish()
}

/// Check one site forever, independent of the others.
async fn watch(s: Shared, c: reqwest::Client, out: Arc<Notifier>) {
    let interval = Duration::from_secs_f64(config::check_interval());
    let mut validators = fetch::Validators::default();
    let mut last_hash = None;
    loop {
        let (enabled, url, selectors) = {
            let g = s.lock().unwrap();
            (g.enabled, g.url.clone(), g.selectors.clone())
        };
        if enabled && !url.is_empty() {
            if let fetch::Page::Body(page) = fetch::fetch_url_content(&c, &url, &mut validators).await {
                // Same bytes as last time: nothing new, so skip the parse.
                let hash = hash_of(&page);
                if last_hash != Some(hash) {
                    let nums = parser::extract(&page, &selectors);
                    if nums.is_empty() {
                        debug(&format!("no numbers from {url}"));
                    } else {
                        last_hash = Some(hash);
                        let mut g = s.lock().unwrap();
                        if g.process_update(nums) {
                            out.dispatch(g.notice());
                            g.save();
                        }
                    }
                }
            }
        }
        tokio::time::sleep(interval).await;
    }
}

// One thread is plenty: the work is network waiting, and it keeps memory low.
#[tokio::main(flavor = "current_thread")]
async fn main() {
    config::load_env_file();
    let saved = site::read_file();
    let sites: Arc<Vec<Shared>> = Arc::new(
        config::load_site_configs()
            .into_iter()
            .map(|c| {
                let mut s = site::Site::new(c.site_id, c.url, c.kind, c.selectors, c.channels);
                s.load(&saved);
                Arc::new(Mutex::new(s))
            })
            .collect(),
    );
    if sites.is_empty() {
        eprintln!("[ERROR] no sites configured: set URL (or URL_1, URL_2, ...)");
        std::process::exit(1);
    }

    let client = fetch::client();
    let available = config::available_channels();
    if !available.telegram && !available.discord {
        eprintln!("[WARN] no notification channel configured: set TELEGRAM_BOT_TOKEN + CHAT_ID and/or DISCORD_WEBHOOK_URL");
    }
    println!(
        "Monitoring {} site(s); notifying: {}{}",
        sites.len(),
        if available.telegram { "telegram " } else { "" },
        if available.discord { "discord" } else { "" }
    );

    let telegram = config::telegram().map(|cfg| bot::Bot::new(telegram::Api::new(client.clone(), cfg), sites.clone()));
    if let Some(b) = &telegram {
        b.startup_message().await;
        tokio::spawn(b.clone().run());
    }
    let discord = config::discord_webhook();
    if let Some(hook) = &discord {
        discord::text(&client, hook, "At Your Service 🍒🍄").await;
    }
    let out = Arc::new(Notifier { client: client.clone(), discord, telegram });

    let tasks: Vec<_> = sites.iter().map(|s| tokio::spawn(watch(s.clone(), client.clone(), out.clone()))).collect();
    for t in tasks {
        let _ = t.await;
    }
}
