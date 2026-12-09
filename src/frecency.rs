use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FrecencyRecord {
    pub count: u64,
    pub last_used: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct FrecencyStore {
    records: HashMap<String, FrecencyRecord>,
}

fn store_path() -> Option<PathBuf> {
    let base = env::var("XDG_DATA_HOME")
        .map(PathBuf::from)
        .ok()
        .or_else(|| env::var("HOME").ok().map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(base.join("launchkey/frecency.json"))
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

impl FrecencyStore {
    pub fn load() -> Self {
        let Some(path) = store_path() else {
            return Self::default();
        };
        let Ok(data) = fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str(&data).unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(path) = store_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, json);
        }
    }

    pub fn record_launch(&mut self, id: &str) {
        let entry = self.records.entry(id.to_string()).or_default();
        entry.count = entry.count.saturating_add(1);
        entry.last_used = now_secs();
        self.save();
    }

    /// Return a frecency bonus score for ranking alongside fuzzy match scores.
    pub fn bonus(&self, id: &str) -> u32 {
        let Some(rec) = self.records.get(id) else {
            return 0;
        };
        let age_hours = now_secs().saturating_sub(rec.last_used) / 3600;
        let recency_weight = match age_hours {
            0..=4 => 4,
            5..=24 => 3,
            25..=168 => 2,
            _ => 1,
        };
        (rec.count as u32).saturating_mul(25).saturating_mul(recency_weight)
    }
}
