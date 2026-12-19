//! Minimal Telegram Bot API client (plain JSON over the shared reqwest client).
use crate::config::TelegramConfig;
use serde_json::{json, Value};
use std::time::Duration;

#[derive(Clone)]
pub struct Api {
    c: reqwest::Client,
    base: String,
    pub chat_id: String,
}

impl Api {
    pub fn new(c: reqwest::Client, cfg: TelegramConfig) -> Self {
        Api { c, base: format!("{}/bot{}", std::env::var("TELEGRAM_API_URL").unwrap_or_else(|_| "https://api.telegram.org".into()), cfg.token), chat_id: cfg.chat_id }
    }

    /// Call a Bot API method; on a flood-limit (429) wait as told and retry once.
    pub async fn call(&self, method: &str, body: Value) -> Result<Value, String> {
        for attempt in 0..2 {
            let r = self.c.post(format!("{}/{method}", self.base)).json(&body).send().await.map_err(|e| e.to_string())?;
            let v: Value = r.json().await.map_err(|e| e.to_string())?;
            if v["ok"].as_bool() == Some(true) {
                return Ok(v["result"].clone());
            }
            let wait = v["parameters"]["retry_after"].as_u64();
            if attempt == 0 && wait.is_some() {
                tokio::time::sleep(Duration::from_secs(wait.unwrap_or(1).min(30))).await;
                continue;
            }
            return Err(v["description"].as_str().unwrap_or("unknown error").to_string());
        }
        Err("retry failed".into())
    }

    /// Send a photo (or plain text when there is no photo / the photo fails). Returns the message id.
    pub async fn send_card(&self, photo: Option<&str>, text: &str, keyboard: Value) -> Result<i64, String> {
        if let Some(p) = photo {
            let body = json!({"chat_id": self.chat_id, "photo": p, "caption": text, "parse_mode": "Markdown", "reply_markup": keyboard});
            match self.call("sendPhoto", body).await {
                Ok(m) => return Ok(m["message_id"].as_i64().unwrap_or(0)),
                Err(e) => eprintln!("[TELEGRAM] sendPhoto failed ({e}); sending text instead"),
            }
        }
        let body = json!({"chat_id": self.chat_id, "text": text, "parse_mode": "Markdown", "reply_markup": keyboard});
        self.call("sendMessage", body).await.map(|m| m["message_id"].as_i64().unwrap_or(0))
    }

    pub async fn send_text(&self, chat_id: &Value, text: &str) -> Result<i64, String> {
        let body = json!({"chat_id": chat_id, "text": text, "parse_mode": "Markdown"});
        self.call("sendMessage", body).await.map(|m| m["message_id"].as_i64().unwrap_or(0))
    }

    pub async fn edit_keyboard(&self, chat_id: &Value, message_id: i64, keyboard: Value) {
        let body = json!({"chat_id": chat_id, "message_id": message_id, "reply_markup": keyboard});
        if let Err(e) = self.call("editMessageReplyMarkup", body).await {
            crate::debug(&format!("editMessageReplyMarkup: {e}"));
        }
    }

    pub async fn answer(&self, callback_id: &str, text: &str) {
        let _ = self.call("answerCallbackQuery", json!({"callback_query_id": callback_id, "text": text})).await;
    }

    pub async fn delete(&self, chat_id: &Value, message_id: i64) {
        let _ = self.call("deleteMessage", json!({"chat_id": chat_id, "message_id": message_id})).await;
    }

    /// Long-poll for updates; returns as soon as one arrives.
    pub async fn updates(&self, offset: i64) -> Result<Vec<Value>, String> {
        let body = json!({"offset": offset, "timeout": 50, "allowed_updates": ["message", "callback_query"]});
        let r = self
            .c
            .post(format!("{}/getUpdates", self.base))
            .timeout(Duration::from_secs(65))
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let v: Value = r.json().await.map_err(|e| e.to_string())?;
        if v["ok"].as_bool() != Some(true) {
            return Err(v["description"].as_str().unwrap_or("getUpdates failed").to_string());
        }
        Ok(v["result"].as_array().cloned().unwrap_or_default())
    }
}
