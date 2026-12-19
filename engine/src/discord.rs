//! Discord notifications through a channel webhook (`DISCORD_WEBHOOK_URL`),
//! laid out like the Telegram message: flag, headline, number, link to the site.
use crate::countries::format_number;
use crate::names::{caption, domain_name};
use crate::site::Notice;
use serde_json::{json, Value};

pub async fn send(c: &reqwest::Client, hook: &str, n: &Notice) {
    let mut desc = caption(&n.numbers.iter().take(1).cloned().collect::<Vec<_>>());
    if n.numbers.len() > 1 {
        desc = caption(&n.numbers);
    }
    // Discord has no per-number buttons on a webhook, so list the numbers as copyable code.
    let list = n.numbers.iter().take(20).map(|x| format!("`{}`", format_number(x, false))).collect::<Vec<_>>().join("\n");
    let mut embed = json!({
        "description": format!("{}\n\n{list}", desc.replace('*', "**")),
        "url": n.url,
        "color": 0x2a78d6,
    });
    if let Some(f) = &n.flag_url {
        embed["image"] = json!({"url": f});
    }
    let label = format!("🌐 Visit Webpage : {}", domain_name(&n.url));
    let button = json!([{"type": 1, "components": [{"type": 2, "style": 5, "label": label, "url": n.url}]}]);
    // Link buttons need ?with_components=true on a plain webhook; fall back to a text link without them.
    if post(c, &format!("{hook}?with_components=true"), json!({"embeds": [embed.clone()], "components": button})).await {
        return;
    }
    embed["description"] = json!(format!("{}\n\n[{label}]({})", embed["description"].as_str().unwrap_or(""), n.url));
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
