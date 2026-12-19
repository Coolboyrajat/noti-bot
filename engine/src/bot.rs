//! Telegram side: notification messages with buttons, and the settings menus.
use crate::countries::{clean_number, format_number};
use crate::site::{Notice, Shared};
use crate::telegram::Api;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const SITES_PER_PAGE: usize = 12;
const PAGINATE_ABOVE: usize = 14;
const MAX_CARDS: usize = 200;

/// What a sent notification message shows, kept so "Back" can redraw its buttons.
#[derive(Clone)]
struct Card {
    message_id: i64,
    site_id: String,
    numbers: Vec<String>,
}

pub struct Bot {
    api: Api,
    sites: Arc<Vec<Shared>>,
    single_mode: AtomicBool,
    cards: Mutex<VecDeque<Card>>,
}

/// `Esimplus` from `https://www.esimplus.me/...`.
pub fn domain_name(url: &str) -> String {
    let host = url.trim_start_matches("https://").trim_start_matches("http://").trim_start_matches("www.");
    capitalize(host.split('/').next().unwrap_or("").split('.').next().unwrap_or(""))
}

fn capitalize(s: &str) -> String {
    let mut ch = s.chars();
    match ch.next() {
        Some(f) => f.to_uppercase().collect::<String>() + &ch.as_str().to_lowercase(),
        None => String::new(),
    }
}

/// Label used in the monitoring menu: the domain, or `E : US` for `/country/us` style URLs.
fn button_name(url: &str, enabled: bool) -> String {
    let main = domain_name(url);
    let parts: Vec<&str> = url.split('/').collect();
    let country = if parts.len() > 3 && parts.iter().any(|p| *p == "country" || *p == "countries") {
        parts.iter().rev().find(|p| !p.is_empty() && **p != "country" && **p != "countries").map(|p| {
            if p.chars().count() <= 3 { p.to_uppercase() } else { capitalize(p) }
        })
    } else {
        None
    };
    let mut name = match country {
        Some(c) => format!("{} : {c}", main.chars().next().unwrap_or('?')),
        None => main,
    };
    if !enabled {
        name.push_str(" : Disabled");
    }
    name
}

fn btn(text: impl Into<String>, data: impl Into<String>) -> Value {
    json!({"text": text.into(), "callback_data": data.into()})
}

fn markup(rows: Vec<Vec<Value>>) -> Value {
    json!({"inline_keyboard": rows})
}

fn caption(numbers: &[String]) -> String {
    match numbers {
        [one] => format!("🎁 *New Number Added* 🎁\n\n`{}` check it out! 💖", one.chars().filter(|c| !c.is_whitespace() && *c != '-').collect::<String>()),
        _ => format!("🎁 *New Numbers Added* 🎁\n\nFound `{}` numbers, check them out! 💖", numbers.len()),
    }
}

impl Bot {
    pub fn new(api: Api, sites: Arc<Vec<Shared>>) -> Arc<Self> {
        Arc::new(Bot { api, sites, single_mode: AtomicBool::new(crate::config::single_mode()), cards: Mutex::new(VecDeque::new()) })
    }

    // ---- notifications -------------------------------------------------

    pub async fn notify(&self, n: &Notice) {
        if n.numbers.is_empty() {
            return;
        }
        // Single mode: one message per number, newest first.
        if n.multiple && !n.initial && self.single_mode.load(Ordering::Relaxed) {
            for num in &n.numbers {
                self.send_card(n, vec![num.clone()]).await;
            }
        } else {
            self.send_card(n, n.numbers.clone()).await;
        }
    }

    async fn send_card(&self, n: &Notice, numbers: Vec<String>) {
        let mut card = Card { message_id: 0, site_id: n.site_id.clone(), numbers };
        let kb = self.main_keyboard(&card, &n.url);
        match self.api.send_card(n.flag_url.as_deref(), &caption(&card.numbers), kb).await {
            Ok(id) => {
                println!("[TELEGRAM] sent {} for {} (message {id})", card.numbers.join(","), n.site_id);
                card.message_id = id;
                let mut cards = self.cards.lock().unwrap();
                cards.push_back(card);
                if cards.len() > MAX_CARDS {
                    cards.pop_front();
                }
            }
            Err(e) => eprintln!("[TELEGRAM] send failed for {}: {e} (numbers: {:?})", n.site_id, card.numbers),
        }
    }

    pub async fn startup_message(&self) {
        let _ = self.api.send_text(&json!(self.api.chat_id), "At Your Service 🍒🍄").await;
    }

    // ---- keyboards -----------------------------------------------------

    fn main_keyboard(&self, card: &Card, url: &str) -> Value {
        let mut rows: Vec<Vec<Value>> = card
            .numbers
            .chunks(2)
            .map(|pair| {
                pair.iter()
                    .map(|num| btn(format_number(num, false), format!("split|{}|{}", card.site_id, clean_number(num))))
                    .collect()
            })
            .collect();
        rows.push(vec![btn("⚙️ Settings", format!("set|{}", card.site_id))]);
        rows.push(vec![json!({"text": format!("🌐 Visit Webpage : {}", domain_name(url)), "url": url})]);
        markup(rows)
    }

    fn settings_keyboard(&self, site_id: &str) -> Value {
        let multiple = self.site(site_id).map(|s| s.lock().unwrap().kind.as_deref() == Some("multiple")).unwrap_or(false);
        let mut rows = vec![vec![btn("Stop Monitoring", format!("mon|{site_id}|0"))]];
        if multiple {
            let status = if self.single_mode.load(Ordering::Relaxed) { "Disable" } else { "Enable" };
            rows.push(vec![btn(format!("Single Mode : {status}"), format!("single|{site_id}"))]);
        }
        rows.push(vec![btn("« Back", format!("back|{site_id}"))]);
        markup(rows)
    }

    fn monitoring_keyboard(&self, site_id: &str, page: usize) -> Value {
        let total = self.sites.len();
        let paged = total > PAGINATE_ABOVE;
        let pages = if paged { total.div_ceil(SITES_PER_PAGE) } else { 1 };
        let page = page.min(pages - 1);
        let (start, end) = if paged { (page * SITES_PER_PAGE, ((page + 1) * SITES_PER_PAGE).min(total)) } else { (0, total) };
        let buttons: Vec<Value> = self.sites[start..end]
            .iter()
            .map(|s| {
                let g = s.lock().unwrap();
                btn(button_name(&g.url, g.enabled), format!("tog|{}|{site_id}|{page}", g.site_id))
            })
            .collect();
        let mut rows: Vec<Vec<Value>> = buttons.chunks(2).map(|c| c.to_vec()).collect();
        let mut nav = vec![];
        if page > 0 {
            nav.push(btn("« Back", format!("mon|{site_id}|{}", page - 1)));
        }
        if page + 1 < pages {
            nav.push(btn("⤜ Next Page »", format!("mon|{site_id}|{}", page + 1)));
        }
        if !nav.is_empty() {
            rows.push(nav);
        }
        rows.push(vec![btn("« Back to Settings", format!("set|{site_id}"))]);
        markup(rows)
    }

    fn site(&self, id: &str) -> Option<&Shared> {
        self.sites.iter().find(|s| s.lock().unwrap().site_id == id)
    }

    // ---- updates -------------------------------------------------------

    pub async fn run(self: Arc<Self>) {
        let _ = self.api.call("deleteWebhook", json!({})).await;
        let mut offset = 0;
        loop {
            match self.api.updates(offset).await {
                Ok(list) => {
                    for u in list {
                        offset = offset.max(u["update_id"].as_i64().unwrap_or(0) + 1);
                        let me = self.clone();
                        tokio::spawn(async move { me.handle(u).await });
                    }
                }
                Err(e) => {
                    eprintln!("[TELEGRAM] polling error: {e}; retrying in 2s");
                    tokio::time::sleep(Duration::from_secs(2)).await;
                }
            }
        }
    }

    fn from_my_chat(&self, chat_id: &Value) -> bool {
        chat_id.as_i64().map(|i| i.to_string()).unwrap_or_default() == self.api.chat_id
    }

    async fn handle(&self, u: Value) {
        if let Some(cb) = u.get("callback_query") {
            self.callback(cb).await;
        } else if let Some(m) = u.get("message") {
            let chat = &m["chat"]["id"];
            if m["text"].as_str().map(|t| t.starts_with("/ping")).unwrap_or(false) {
                let _ = self.api.send_text(chat, "I am now online 🌐").await;
                if let Some(id) = m["message_id"].as_i64() {
                    self.api.delete(chat, id).await;
                }
            }
        }
    }

    async fn callback(&self, cb: &Value) {
        let id = cb["id"].as_str().unwrap_or("");
        let chat = &cb["message"]["chat"]["id"];
        let Some(msg_id) = cb["message"]["message_id"].as_i64() else { return };
        // Only the configured chat can use the buttons.
        if !self.from_my_chat(chat) {
            return;
        }
        let data = cb["data"].as_str().unwrap_or("");
        let parts: Vec<&str> = data.split('|').collect();
        match parts.as_slice() {
            ["split", _, number] => {
                let text = format!("`{}`", format_number(number, true));
                if let Ok(mid) = self.api.send_text(chat, &text).await {
                    let api = self.api.clone();
                    let chat = chat.clone();
                    tokio::spawn(async move {
                        tokio::time::sleep(Duration::from_secs(30)).await;
                        api.delete(&chat, mid).await;
                    });
                }
                self.api.answer(id, "Number split!").await;
            }
            ["set", site] => {
                self.api.edit_keyboard(chat, msg_id, self.settings_keyboard(site)).await;
                self.api.answer(id, "").await;
            }
            ["mon", site, page] => {
                self.api.edit_keyboard(chat, msg_id, self.monitoring_keyboard(site, page.parse().unwrap_or(0))).await;
                self.api.answer(id, "").await;
            }
            ["tog", target, site, page] => {
                let Some(t) = self.site(target) else {
                    return self.api.answer(id, &format!("Error: Website {target} not found")).await;
                };
                let (name, enabled) = {
                    let mut g = t.lock().unwrap();
                    g.enabled = !g.enabled;
                    (domain_name(&g.url), g.enabled)
                };
                println!("Monitoring {} for {name} Website", if enabled { "started" } else { "stopped" });
                self.api.edit_keyboard(chat, msg_id, self.monitoring_keyboard(site, page.parse().unwrap_or(0))).await;
                self.api.answer(id, &format!("Monitoring {} for {name} Website", if enabled { "enabled" } else { "disabled" })).await;
            }
            ["single", site] => {
                let now = !self.single_mode.fetch_xor(true, Ordering::Relaxed);
                self.api.edit_keyboard(chat, msg_id, self.settings_keyboard(site)).await;
                self.api.answer(id, &format!("Single Mode {}", if now { "Enabled" } else { "Disabled" })).await;
            }
            ["back", site] => {
                let Some(url) = self.site(site).map(|s| s.lock().unwrap().url.clone()) else {
                    return self.api.answer(id, "Website not found.").await;
                };
                let card = self.cards.lock().unwrap().iter().find(|c| c.message_id == msg_id).cloned();
                // After a restart the numbers are gone; keep the Settings and Visit buttons.
                let card = card.unwrap_or(Card { message_id: msg_id, site_id: site.to_string(), numbers: vec![] });
                self.api.edit_keyboard(chat, msg_id, self.main_keyboard(&card, &url)).await;
                self.api.answer(id, "Returned to main view.").await;
            }
            _ => self.api.answer(id, "Invalid format").await,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(domain_name("https://www.esimplus.me/x"), "Esimplus");
        assert_eq!(button_name("https://sms.com/", true), "Sms");
        assert_eq!(button_name("https://sms.com/country/us", false), "S : US : Disabled");
        assert_eq!(button_name("https://sms.com/countries/germany", true), "S : Germany");
    }

    #[test]
    fn captions() {
        assert!(caption(&["+1 234-5".into()]).contains("`+12345`"));
        assert!(caption(&["1".into(), "2".into()]).contains("Found `2` numbers"));
    }
}
