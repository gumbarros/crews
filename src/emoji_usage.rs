// The emoji you use, so the picker can show them first and the : list can rank them up. They
// only live on this machine, next to the aliases in the data directory. Every instance shares
// the file: a use reloads it first, so uses from another instance are kept.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};

use serde::{Deserialize, Serialize};

use crate::utils::{get_epoch_ms, project_dirs, write_atomic};

const USAGE_FILE: &str = "emoji_usage.json";
// A use counts half as much after two weeks, so a burst of 🎉 doesn't stay on top for good
const HALF_LIFE_SECS: f64 = 14.0 * 24.0 * 3600.0;
const MAX_KEPT: usize = 200;

// The score as of `at`, decayed when read
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Use {
    score: f64,
    at: u64,
}

// Keyed by the emoji itself, so reactions under different names ("like", "yes") count as one
pub type Usage = HashMap<String, Use>;

static USAGE: LazyLock<Mutex<Usage>> = LazyLock::new(|| Mutex::new(load()));

fn path() -> Option<PathBuf> {
    Some(project_dirs()?.data_dir().join(USAGE_FILE))
}

fn load() -> Usage {
    path()
        .and_then(|path| fs::read_to_string(path).ok())
        .and_then(|content| serde_json::from_str(&content).ok())
        .unwrap_or_default()
}

fn now() -> u64 {
    (get_epoch_ms() / 1000) as u64
}

pub fn record(unicode: &str) {
    let mut usage = load();
    bump(&mut usage, unicode, now());

    if let Some(path) = path() {
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let json = serde_json::to_string(&usage).expect("Failed to serialize emoji usage");
        let _ = write_atomic(&path, json.as_bytes());
    }

    *USAGE.lock().unwrap() = usage;
}

// Picks up uses from another instance, when a picker opens
pub fn reload() {
    *USAGE.lock().unwrap() = load();
}

// How much the emoji is used, 0 for one never used
pub fn score(unicode: &str) -> f64 {
    USAGE.lock().unwrap().get(unicode).map_or(0.0, |entry| decayed(entry, now()))
}

// The most used emoji, most used first
pub fn top(count: usize) -> Vec<String> {
    ranked(&USAGE.lock().unwrap(), now(), count)
}

fn decayed(entry: &Use, now: u64) -> f64 {
    entry.score * 0.5f64.powf(now.saturating_sub(entry.at) as f64 / HALF_LIFE_SECS)
}

fn bump(usage: &mut Usage, unicode: &str, now: u64) {
    let score = usage.get(unicode).map_or(0.0, |entry| decayed(entry, now)) + 1.0;
    usage.insert(unicode.to_string(), Use { score, at: now });
    if usage.len() > MAX_KEPT {
        let keep = ranked(usage, now, MAX_KEPT);
        usage.retain(|unicode, _| keep.contains(unicode));
    }
}

fn ranked(usage: &Usage, now: u64, count: usize) -> Vec<String> {
    let mut scored: Vec<(f64, &String)> =
        usage.iter().map(|(unicode, entry)| (decayed(entry, now), unicode)).collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(b.1)));
    scored.into_iter().take(count).map(|(_, unicode)| unicode.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: u64 = 24 * 3600;

    #[test]
    fn often_beats_once_and_recent_beats_long_ago() {
        let mut usage = Usage::new();
        bump(&mut usage, "🎉", 0);
        bump(&mut usage, "🎉", 0);
        bump(&mut usage, "👍", 0);
        assert_eq!(ranked(&usage, 0, 5), vec!["🎉", "👍"]);

        // Two uses a month and a half ago weigh less than one today
        bump(&mut usage, "❤️", 45 * DAY);
        assert_eq!(ranked(&usage, 45 * DAY, 1), vec!["❤️"]);
    }

    #[test]
    fn keeps_only_the_most_used() {
        let mut usage = Usage::new();
        for index in 0..=MAX_KEPT {
            bump(&mut usage, &index.to_string(), index as u64);
        }
        assert_eq!(usage.len(), MAX_KEPT);
        assert!(!usage.contains_key("0"));
    }
}
