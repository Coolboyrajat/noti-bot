//! Discord notifications through a channel webhook (`DISCORD_WEBHOOK_URL`).
use crate::site::Notice;
use serde_json::json;

pub async fn send(c: &reqwest::Client, hook: &str, n: &Notice) {
    let title = if n.numbers.len() == 1 { "New Number Added" } else { "New Numbers Added" };
    let list = n.numbers.iter().take(20).map(|x| format!("`{x}`")).collect::<Vec<_>>().join("\n");
    let mut embed = json!({
        "title": title,
        "description": list,
        "url": n.url,
        "color": 0x2a78d6,
        "footer": {"text": n.url},
    });
    if let Some(f) = &n.flag_url {
        embed["thumbnail"] = json!({"url": f});
    }
    match c.post(hook).json(&json!({"embeds": [embed]})).send().await {
        Ok(r) if r.status().is_success() => println!("[DISCORD] sent {}", n.numbers.join(",")),
        Ok(r) => eprintln!("[DISCORD] webhook returned {}", r.status()),
        Err(e) => eprintln!("[DISCORD] webhook failed: {e}"),
    }
}
