//! Discord notifications through a channel webhook (`DISCORD_WEBHOOK_URL`),
//! laid out like the Telegram message: flag, headline, number, link to the site.
use crate::countries::format_number;
use crate::names::{caption, domain_name};
use crate::site::Notice;
use serde_json::{json, Value};

const COLOR: u32 = 0x2a78d6;

pub async fn send(c: &reqwest::Client, hook: &str, n: &Notice) {
    // Same text as Telegram. Only several numbers are listed, since Discord has no per-number buttons.
    let mut text = caption(&n.numbers).replace('*', "**");
    if n.numbers.len() > 1 {
        let list = n.numbers.iter().take(20).map(|x| format!("`{}`", format_number(x, false))).collect::<Vec<_>>().join("\n");
        text = format!("{text}\n\n{list}");
    }
    let label = format!("🌐 Visit Webpage : {}", domain_name(&n.url));
    // Like Telegram: flag on top, then the text, then the link button.
    let mut embeds = vec![];
    if let Some(f) = &n.flag_url {
        embeds.push(json!({"image": {"url": f}, "color": COLOR}));
    }
    embeds.push(json!({"description": text, "color": COLOR}));
    let button = json!([{"type": 1, "components": [{"type": 2, "style": 5, "label": label, "url": n.url}]}]);
    // Link buttons need ?with_components=true on a plain webhook; fall back to a text link without them.
    if post(c, &format!("{hook}?with_components=true"), json!({"embeds": embeds, "components": button})).await {
        return;
    }
    if let Some(last) = embeds.last_mut() {
        last["description"] = json!(format!("{text}\n\n[{label}]({})", n.url));
    }
    post(c, hook, json!({"embeds": embeds})).await;
}

/// One-line message (startup notice).
pub async fn text(c: &reqwest::Client, hook: &str, msg: &str) {
    post(c, hook, json!({"content": msg})).await;
}

async fn post(c: &reqwest::Client, url: &str, body: Value) -> bool {
    match c.post(url).json(&body).send().await {
        Ok(r) if r.status().is_success() => {
            println!("[DISCORD] sent");
            true
        }
        Ok(r) => {
            eprintln!("[DISCORD] webhook returned {}", r.status());
            false
        }
        Err(e) => {
            eprintln!("[DISCORD] webhook failed: {e}");
            false
        }
    }
}
