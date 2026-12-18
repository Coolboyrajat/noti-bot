//! Discord notifications through a channel webhook (DISCORD_WEBHOOK_URL).
use crate::config::discord_webhook;
use serde_json::{json, Value};

fn strs(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}

/// Same selection the Telegram side uses: numbers newer than the previous last number.
fn new_numbers(data: &Value) -> Vec<String> {
    if let Some(n) = data["number"].as_str() {
        return vec![n.to_string()];
    }
    let all = strs(&data["numbers"]);
    if data["is_initial_run"].as_bool().unwrap_or(false) {
        return all.into_iter().take(1).collect();
    }
    match data["previous_last_number"].as_str().and_then(|p| all.iter().position(|n| n == p)) {
        Some(pos) => all[..pos].to_vec(),
        None => all,
    }
}

pub fn spawn_notify(c: reqwest::Client, data: Value) {
    if !strs(&data["channels"]).iter().any(|c| c == "discord") {
        return;
    }
    let Some(hook) = discord_webhook() else {
        eprintln!("[WARN] site {} selects discord but DISCORD_WEBHOOK_URL is not set", data["site_id"]);
        return;
    };
    tokio::spawn(async move {
        let nums = new_numbers(&data);
        if nums.is_empty() {
            return;
        }
        let title = if nums.len() == 1 { "New Number Added" } else { "New Numbers Added" };
        let list = nums.iter().take(20).map(|n| format!("`{n}`")).collect::<Vec<_>>().join("\n");
        let mut embed = json!({
            "title": title,
            "description": list,
            "url": data["url"],
            "color": 0x2a78d6,
            "footer": {"text": data["url"].as_str().unwrap_or("")},
        });
        if let Some(f) = data["flag_url"].as_str() {
            embed["thumbnail"] = json!({"url": f});
        }
        match c.post(&hook).json(&json!({"embeds": [embed]})).send().await {
            Ok(r) if r.status().is_success() => {}
            Ok(r) => eprintln!("Discord webhook returned {}", r.status()),
            Err(e) => eprintln!("Discord webhook failed: {e}"),
        }
    });
}
