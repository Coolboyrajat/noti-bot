//! Discord notifications through a channel webhook (`DISCORD_WEBHOOK_URL`),
//! laid out like the Telegram message: flag, headline, number, link to the site.
use crate::countries::{clean_number, flag_url};
use crate::names::{caption, domain_name};
use crate::site::Notice;
use serde_json::{json, Value};

const COLOR: u32 = 0x2a78d6;

pub async fn send(c: &reqwest::Client, hook: &str, n: &Notice) {
    // Same text as Telegram. Only for several numbers, list them raw (+15738477131) under
    // "Found N numbers", since Discord has no per-number buttons.
    let mut text = caption(&n.numbers).replace('*', "**");
    if n.numbers.len() > 1 {
        // Two numbers per row, rows separated by a blank line.
        let rows: Vec<String> = n
            .numbers
            .iter()
            .take(20)
            .map(|x| format!("`+{}`", clean_number(x)))
            .collect::<Vec<_>>()
            .chunks(2)
            .map(|pair| pair.join("  "))
            .collect();
        let list = rows.join("\n\n");
        text = format!("{text}\n\n{list}");
    }
    let label = format!("🌐 Visit Webpage : {}", domain_name(&n.url));
    let mut embed = json!({"description": text, "color": COLOR});
    if let Some(f) = n.numbers.first().and_then(|x| flag_url(x)) {
        embed["image"] = json!({"url": f});
    }
    let button = json!([{"type": 1, "components": [{"type": 2, "style": 5, "label": label, "url": n.url}]}]);
    // Link buttons need ?with_components=true on a plain webhook; fall back to a text link without them.
    if post(c, &format!("{hook}?with_components=true"), json!({"embeds": [embed.clone()], "components": button})).await {
        return;
    }
    embed["description"] = json!(format!("{text}\n\n[{label}]({})", n.url));
    post(c, hook, json!({"embeds": [embed]})).await;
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
