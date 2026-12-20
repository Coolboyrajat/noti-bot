//! Per-site state machine and persistence (website_data.json).
use crate::config::Channels;
use std::sync::{Arc, Mutex};
use serde_json::{json, Map, Value};

pub type Shared = Arc<Mutex<Site>>;

pub const DATA_FILE: &str = "website_data.json";

pub struct Site {
    pub site_id: String,
    pub url: String,
    pub kind: Option<String>, // "single" | "multiple" | detected
    pub enabled: bool,
    pub is_initial_run: bool,
    pub last_number: Option<String>,
    pub previous_last_number: Option<String>,
    pub latest_numbers: Vec<String>,
    /// Numbers that appeared in the last announced change (multiple-number sites).
    pub new_numbers: Vec<String>,
    pub selectors: Vec<String>,
    pub channels: Channels,
}

/// What to announce for one detected change; shared by every channel.
#[derive(Clone)]
pub struct Notice {
    pub site_id: String,
    pub url: String,
    pub multiple: bool,
    pub initial: bool,
    /// Numbers to announce (newest first).
    pub numbers: Vec<String>,
    pub channels: Channels,
}

/// Numbers in `all` that were not in `seen`, in page order.
fn unseen(all: &[String], seen: &[String]) -> Vec<String> {
    all.iter().filter(|n| !seen.contains(n)).cloned().collect()
}

impl Site {
    pub fn new(site_id: String, url: String, kind: Option<String>, selectors: Vec<String>, channels: Channels) -> Self {
        Site {
            site_id, url, kind, enabled: true, is_initial_run: true,
            last_number: None, previous_last_number: None, latest_numbers: vec![], new_numbers: vec![], selectors, channels,
        }
    }

    fn is_multiple(&self) -> bool {
        self.kind.as_deref() == Some("multiple")
    }

    /// Returns true when a notification should be sent.
    pub fn process_update(&mut self, data: Vec<String>) -> bool {
        if data.is_empty() {
            return false;
        }
        if self.kind.is_none() {
            self.kind = Some(if data.len() > 1 { "multiple" } else { "single" }.to_string());
        }
        let first = data[0].clone();
        let multiple = self.is_multiple();

        if self.last_number.is_none() || (multiple && self.latest_numbers.is_empty()) {
            self.apply(data, true);
            return true;
        }
        if multiple {
            // Only numbers never seen before count. Old ones dropping off the page or the list
            // reordering must not produce an (empty) announcement.
            let fresh = unseen(&data, &self.latest_numbers);
            if fresh.is_empty() {
                self.latest_numbers = data;
                return false;
            }
            self.apply(data, false);
            self.new_numbers = fresh;
            return true;
        }
        let changed = self.last_number.as_deref() != Some(first.as_str());
        if changed {
            self.apply(data, false);
        }
        changed
    }

    fn apply(&mut self, data: Vec<String>, initial: bool) {
        let first = data[0].clone();
        if initial {
            self.last_number = Some(first);
            self.previous_last_number = self.last_number.clone();
        } else {
            self.previous_last_number = self.last_number.clone();
            self.last_number = Some(first);
        }
        self.is_initial_run = initial;
        if self.is_multiple() {
            self.latest_numbers = data;
        }
    }

    pub fn notice(&self) -> Notice {
        let numbers = if !self.is_multiple() {
            self.last_number.iter().cloned().collect()
        } else if self.is_initial_run {
            self.latest_numbers.iter().take(1).cloned().collect()
        } else {
            self.new_numbers.clone()
        };
        Notice {
            site_id: self.site_id.clone(),
            url: self.url.clone(),
            multiple: self.is_multiple(),
            initial: self.is_initial_run,
            numbers,
            channels: self.channels,
        }
    }

    pub fn load(&mut self, file: &Map<String, Value>) {
        let Some(d) = file.get(&self.site_id).and_then(|v| v.as_object()) else { return };
        let s = |v: &Value| match v {
            Value::String(s) => Some(s.clone()),
            Value::Null => None,
            o => Some(o.to_string()),
        };
        self.last_number = d.get("last_number").and_then(s);
        self.previous_last_number = d.get("previous_last_number").and_then(s).or_else(|| self.last_number.clone());
        if let Some(Value::Array(a)) = d.get("latest_numbers") {
            self.latest_numbers = a.iter().filter_map(s).collect();
        }
        if self.last_number.is_none() {
            self.last_number = self.latest_numbers.first().map(|n| n.trim_start_matches('+').to_string());
        }
    }

    pub fn save(&self) {
        let mut file = read_file();
        let entry = file.entry(self.site_id.clone()).or_insert_with(|| json!({}));
        if !entry.is_object() {
            *entry = json!({});
        }
        entry["last_number"] = json!(self.last_number);
        if self.is_multiple() {
            entry["previous_last_number"] = json!(self.previous_last_number);
            entry["latest_numbers"] = json!(self.latest_numbers);
        }
        if let Err(e) = std::fs::write(DATA_FILE, Value::Object(file).to_string()) {
            eprintln!("Error saving website data: {e}");
        }
    }
}

pub fn read_file() -> Map<String, Value> {
    std::fs::read_to_string(DATA_FILE)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| if let Value::Object(m) = v { Some(m) } else { None })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn unseen_numbers() {
        assert_eq!(unseen(&v(&["3", "2", "1"]), &v(&["2", "1"])), v(&["3"]));
        assert_eq!(unseen(&v(&["3", "2"]), &v(&[])), v(&["3", "2"]));
        assert!(unseen(&v(&["2", "1"]), &v(&["3", "2", "1"])).is_empty());
    }

    #[test]
    fn dropped_or_reordered_numbers_do_not_notify() {
        let mut s = Site::new("site_1".into(), "https://x.com".into(), None, vec![], Channels::default());
        assert!(s.process_update(v(&["3", "2", "1"])));
        // an old number dropped off the page: the set changed, nothing is new
        assert!(!s.process_update(v(&["3", "2"])));
        // same numbers, different order
        assert!(!s.process_update(v(&["2", "3"])));
        // a new one while the first stays put lower down still counts
        assert!(s.process_update(v(&["2", "3", "9"])));
        assert_eq!(s.notice().numbers, v(&["9"]));
    }

    #[test]
    fn first_run_then_change() {
        let mut s = Site::new("site_1".into(), "https://x.com".into(), None, vec![], Channels::default());
        assert!(s.process_update(v(&["2", "1"])));
        assert_eq!(s.notice().numbers, v(&["2"]));
        assert!(!s.process_update(v(&["2", "1"])));
        assert!(s.process_update(v(&["4", "3", "2", "1"])));
        assert_eq!(s.notice().numbers, v(&["4", "3"]));
    }

    #[test]
    fn single_site_announces_last_number() {
        let mut s = Site::new("site_1".into(), "https://x.com".into(), Some("single".into()), vec![], Channels::default());
        assert!(s.process_update(v(&["10"])));
        assert!(s.process_update(v(&["11"])));
        assert_eq!(s.notice().numbers, v(&["11"]));
    }
}
