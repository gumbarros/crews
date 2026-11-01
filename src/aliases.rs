// Aliases for quick switcher results, typed in place of the name to jump straight to a chat,
// channel or person. They only live on this machine, so they go in the data directory instead of
// the cache, which macOS may clear. Every instance shares the file.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;


use crate::utils::{project_dirs, write_atomic};

const ALIASES_FILE: &str = "aliases.json";

// Keyed by what a result points at: "chat:<id>", "channel:<id>" or "person:<user id>". A one-on-one
// chat is keyed by the person, so the alias follows them between "New chat" and their chat.
pub type Aliases = HashMap<String, String>;

pub fn normalize(alias: &str) -> String {
    alias.trim().to_lowercase()
}

fn path() -> Option<PathBuf> {
    Some(
        project_dirs()?
            .data_dir()
            .join(ALIASES_FILE),
    )
}

pub fn load() -> Aliases {
    path()
        .and_then(|path| fs::read_to_string(path).ok())
        .and_then(|content| serde_json::from_str(&content).ok())
        .unwrap_or_default()
}

// Applies the change to what is on disk, so aliases set from another instance are kept, and
// returns the result. An empty alias removes it.
pub fn set(key: &str, alias: &str) -> Aliases {
    let mut aliases = load();
    apply(&mut aliases, key, alias);

    if let Some(path) = path() {
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let json = serde_json::to_string_pretty(&aliases).expect("Failed to serialize aliases");
        let _ = write_atomic(&path, json.as_bytes());
    }

    aliases
}

// An alias points at one result, setting it on another moves it there
fn apply(aliases: &mut Aliases, key: &str, alias: &str) {
    let alias = normalize(alias);
    aliases.remove(key);
    if alias.is_empty() {
        return;
    }
    aliases.retain(|_, other| *other != alias);
    aliases.insert(key.to_string(), alias);
}

// Whether saving the alias on this key takes it from another result
pub fn is_taken(aliases: &Aliases, key: &str, alias: &str) -> bool {
    let alias = normalize(alias);
    !alias.is_empty()
        && aliases
            .iter()
            .any(|(other_key, other)| other_key != key && *other == alias)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setting_an_alias_moves_it_and_empty_removes_it() {
        let mut aliases = Aliases::new();
        apply(&mut aliases, "chat:a", " FE ");
        assert_eq!(aliases.get("chat:a").map(String::as_str), Some("fe"));

        apply(&mut aliases, "channel:b", "fe");
        assert_eq!(aliases.get("chat:a"), None);
        assert_eq!(aliases.get("channel:b").map(String::as_str), Some("fe"));
        assert!(is_taken(&aliases, "chat:a", "Fe"));
        assert!(!is_taken(&aliases, "channel:b", "fe"));

        apply(&mut aliases, "channel:b", "  ");
        assert!(aliases.is_empty());
    }
}
