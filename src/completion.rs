// Completes what's typed after an @ or a : in the draft: a mention or an emoji, picked from a list
// above the message box
use crate::api::Profile;
use crate::draft::{Span, SpanKind};
use crate::types::Emoji;
use indexmap::IndexMap;
use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    Mention,
    Emoji,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query {
    pub trigger: Trigger,
    // From the trigger character to the cursor, what accepting an item replaces
    pub range: Range<usize>,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Accept {
    Text(String),
    Mention { name: String, mri: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub label: String,
    pub detail: String,
    // An emoji, shown in the color emoji font before the label
    pub glyph: Option<String>,
    pub accept: Accept,
}

pub const MAX_ITEMS: usize = 8;

// What the list above the message box shows
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletionList {
    pub items: Vec<Item>,
    pub selected: usize,
}

// The @ or : being typed at the cursor. It has to start a word, so an email address or the time
// "10:30" don't count, and not sit in code, a link or a mention. A mention needs a letter after
// the @, and an emoji two after the colon, so a plain ":" in a sentence doesn't open the list.
pub fn query(text: &str, cursor: usize, spans: &[Span]) -> Option<Query> {
    let line_start = text[..cursor].rfind('\n').map_or(0, |index| index + 1);
    let line = &text[line_start..cursor];
    for (index, char) in line.char_indices().rev() {
        let trigger = match char {
            '@' => Trigger::Mention,
            ':' => Trigger::Emoji,
            _ => continue,
        };
        let starts_word = line[..index]
            .chars()
            .next_back()
            .is_none_or(|before| before.is_whitespace() || "([{\"'".contains(before));
        let typed = &line[index + 1..];
        let fits = match trigger {
            Trigger::Mention => {
                !typed.is_empty()
                    && typed.chars().count() <= 40
                    && !typed.starts_with(' ')
                    && !typed.contains("  ")
                    && typed.matches(' ').count() <= 2
                    && typed.chars().all(|char| char.is_alphanumeric() || " .-'".contains(char))
            }
            Trigger::Emoji => {
                typed.chars().count() >= 2
                    && typed.chars().all(|char| char.is_alphanumeric() || "_-+".contains(char))
            }
        };
        let start = line_start + index;
        let in_span = spans.iter().any(|span| {
            !matches!(span.kind, SpanKind::Bold | SpanKind::Italic | SpanKind::Underline | SpanKind::Strikethrough)
                && span.range.start <= start
                && start < span.range.end
        });
        if starts_word && fits && !in_span {
            return Some(Query {
                trigger,
                range: start..cursor,
                text: typed.to_string(),
            });
        }
        // The nearest trigger decides: an earlier one would complete across it
        return None;
    }
    None
}

// Emoji whose name or keywords start with the query, the exact name first, then names, the ones
// you use most first within each. The names are Teams' (as in
// reactions), minus the code point some of them start with.
pub fn emoji_items(
    query: &str,
    emoji_map: &IndexMap<String, Emoji>,
    usage: impl Fn(&str) -> f64,
) -> Vec<Item> {
    let query = query.to_lowercase();
    let mut ranked: Vec<(u8, f64, usize, &str, &Emoji)> = Vec::new();
    for (order, (id, emoji)) in emoji_map.iter().enumerate() {
        let name = emoji_name(id);
        // The file runs in Teams' category order, so :heart: comes after :hearteyes: and two dozen others
        let rank = if name == query {
            0
        } else if name.starts_with(&query) {
            1
        } else if emoji.keywords.iter().any(|keyword| {
            keyword.to_lowercase().split_whitespace().any(|word| word.starts_with(&query))
        }) {
            2
        } else if name.contains(&query) {
            3
        } else {
            continue;
        };
        ranked.push((rank, usage(&emoji.unicode), order, name, emoji));
    }
    // The ones you use most rise within their group, but never above a closer match
    ranked.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)).then(a.2.cmp(&b.2)));
    let mut items: Vec<Item> = Vec::new();
    for (_, _, _, name, emoji) in ranked {
        if items.iter().any(|item| item.glyph.as_deref() == Some(emoji.unicode.as_str())) {
            continue;
        }
        items.push(Item {
            label: format!(":{name}:"),
            detail: emoji.keywords.first().cloned().unwrap_or_default(),
            glyph: Some(emoji.unicode.clone()),
            accept: Accept::Text(emoji.unicode.clone()),
        });
        if items.len() == MAX_ITEMS {
            break;
        }
    }
    items
}

// People whose name, or its words from one on, start with what's typed; then those whose email does
pub fn mention_items<'a>(query: &str, people: impl IntoIterator<Item = &'a Profile>) -> Vec<Item> {
    let query = query.to_lowercase();
    let mut ranked: Vec<(u8, String, &Profile)> = Vec::new();
    for person in people {
        let Some(name) = person.display_name.as_deref().filter(|name| !name.trim().is_empty()) else {
            continue;
        };
        let lower = name.to_lowercase();
        let words: Vec<&str> = lower.split_whitespace().collect();
        let mail = person.mail.as_deref().unwrap_or_default().to_lowercase();
        let rank = if lower.starts_with(&query) {
            0
        } else if (1..words.len()).any(|from| words[from..].join(" ").starts_with(&query)) {
            1
        } else if !query.is_empty() && mail.starts_with(&query) {
            2
        } else {
            continue;
        };
        ranked.push((rank, lower, person));
    }
    ranked.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    ranked
        .into_iter()
        .take(MAX_ITEMS)
        .map(|(_, _, person)| {
            let name = person.display_name.clone().unwrap_or_default().trim().to_string();
            Item {
                label: name.clone(),
                detail: person.job_title.clone().or_else(|| person.mail.clone()).unwrap_or_default(),
                glyph: None,
                accept: Accept::Mention {
                    name,
                    mri: format!("8:orgid:{}", person.id),
                },
            }
        })
        .collect()
}

pub fn emoji_name(id: &str) -> &str {
    match id.split_once('_') {
        Some((code, name)) if code.chars().all(|char| char.is_ascii_hexdigit()) => name,
        _ => id,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query_at_end(text: &str) -> Option<(Trigger, String)> {
        query(text, text.len(), &[]).map(|query| (query.trigger, query.text))
    }

    #[test]
    fn finds_the_word_being_completed() {
        assert_eq!(query_at_end("hi @ti"), Some((Trigger::Mention, "ti".to_string())));
        assert_eq!(query_at_end("cc @Tijn Ra"), Some((Trigger::Mention, "Tijn Ra".to_string())));
        assert_eq!(query_at_end("nice :sli"), Some((Trigger::Emoji, "sli".to_string())));
        assert_eq!(query_at_end("line\n(:+1"), Some((Trigger::Emoji, "+1".to_string())));
    }

    #[test]
    fn leaves_ordinary_text_alone() {
        assert_eq!(query_at_end("mail marta@contoso.com"), None);
        assert_eq!(query_at_end("hi @"), None);
        assert_eq!(query_at_end("at 10:30"), None);
        assert_eq!(query_at_end("note: s"), None);
        assert_eq!(query_at_end("hey :s"), None);
        assert_eq!(query_at_end("@ana done:"), None);
        assert_eq!(query_at_end("@ana  "), None);
        assert_eq!(query_at_end("@ana\nnext"), None);
    }

    #[test]
    fn the_range_runs_from_the_trigger_to_the_cursor() {
        let found = query("say :smi now", 8, &[]).unwrap();
        assert_eq!(found.range, 4..8);
        assert_eq!(found.text, "smi");
    }

    #[test]
    fn not_inside_code_or_a_mention() {
        let code = [Span { range: 0..10, kind: SpanKind::InlineCode }];
        assert_eq!(query("run :smile", 10, &code), None);
        let italic = [Span { range: 0..10, kind: SpanKind::Italic }];
        assert!(query("run :smile", 10, &italic).is_some());
    }

    fn person(id: &str, name: &str, mail: &str) -> Profile {
        Profile {
            id: id.to_string(),
            display_name: Some(name.to_string()),
            mail: Some(mail.to_string()),
            ..Default::default()
        }
    }

    #[test]
    fn people_by_name_then_later_name_words_then_email() {
        let people = [
            person("1", "Tijn Vandenberg", "tijn@contoso.com"),
            person("2", "Ana Tijnsen", "ana@contoso.com"),
            person("3", "Rafa Mendes", "tmendes@contoso.com"),
            person("4", "Tijana Ruiz", "tijana@contoso.com"),
        ];
        let labels = |query: &str| -> Vec<String> {
            mention_items(query, &people).into_iter().map(|item| item.label).collect()
        };
        assert_eq!(labels("tij"), vec!["Tijana Ruiz", "Tijn Vandenberg", "Ana Tijnsen"]);
        assert_eq!(labels("TIJN VA"), vec!["Tijn Vandenberg"]);
        assert_eq!(labels("tm"), vec!["Rafa Mendes"]);
        assert_eq!(
            mention_items("ana", &people)[0].accept,
            Accept::Mention { name: "Ana Tijnsen".to_string(), mri: "8:orgid:2".to_string() }
        );
    }

    #[test]
    fn emoji_by_name_then_keyword_without_repeats() {
        let emoji_map: IndexMap<String, Emoji> = serde_json::from_str(
            r#"{
                "1f642_slightlysmilingface": {"unicode": "🙂", "category": "", "keywords": ["slightly smiling face"]},
                "smile": {"unicode": "🙂", "category": "", "keywords": ["smile"]},
                "laugh": {"unicode": "😆", "category": "", "keywords": ["laughing", "smile"]},
                "sloth": {"unicode": "🦥", "category": "", "keywords": ["sloth"]}
            }"#,
        )
        .unwrap();
        let labels: Vec<String> = emoji_items("sl", &emoji_map, |_| 0.0).into_iter().map(|item| item.label).collect();
        assert_eq!(labels, vec![":slightlysmilingface:", ":sloth:"]);
        let labels: Vec<String> = emoji_items("smi", &emoji_map, |_| 0.0).into_iter().map(|item| item.label).collect();
        assert_eq!(labels, vec![":smile:", ":laugh:"]);
    }

    #[test]
    fn emoji_named_exactly_first() {
        let emoji_map: IndexMap<String, Emoji> = serde_json::from_str(
            r#"{
                "hearteyes": {"unicode": "😍", "category": "", "keywords": ["heart eyes"]},
                "heartpink": {"unicode": "🩷", "category": "", "keywords": ["pink heart"]},
                "heart": {"unicode": "❤️", "category": "", "keywords": ["red heart"]}
            }"#,
        )
        .unwrap();
        let labels: Vec<String> = emoji_items("heart", &emoji_map, |_| 0.0).into_iter().map(|item| item.label).collect();
        assert_eq!(labels, vec![":heart:", ":hearteyes:", ":heartpink:"]);

        // Used a lot, 🩷 passes 😍 but not the exact name
        let pink = |unicode: &str| if unicode == "🩷" { 3.0 } else { 0.0 };
        let labels: Vec<String> = emoji_items("heart", &emoji_map, pink).into_iter().map(|item| item.label).collect();
        assert_eq!(labels, vec![":heart:", ":heartpink:", ":hearteyes:"]);
    }
}
