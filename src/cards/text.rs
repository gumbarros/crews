// Plain text of a card, for when it can't be drawn and for copy, reply and previews

use super::adaptive::{Card, Element, Node, WidthClass};
use super::markdown;
use chrono::{DateTime, Local};
use regex::Regex;
use std::sync::LazyLock;

// The fallback chain: the activity's summary, the card's fallbackText, the card's own text, "Card"
pub fn plain_text(summary: Option<&str>, cards: &[Card]) -> String {
    if let Some(summary) = summary.map(str::trim).filter(|summary| !summary.is_empty()) {
        return summary.to_string();
    }
    if let Some(fallback) = cards.iter().find_map(|card| card.fallback_text.as_deref()) {
        return fallback.trim().to_string();
    }
    let text = cards
        .iter()
        .map(card_text)
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    if text.is_empty() { "Card".to_string() } else { text }
}

pub fn card_text(card: &Card) -> String {
    let mut lines = Vec::new();
    nodes_text(&card.body, &mut lines);
    lines.join("\n")
}

fn nodes_text(nodes: &[Node], lines: &mut Vec<String>) {
    // The standard width: what a reader of the copied text would have seen
    for node in nodes.iter().filter(|node| node.common.shows_at(WidthClass::Standard)) {
        match &node.element {
            Element::TextBlock(text) => push(lines, markdown::to_plain(&expand_functions(&text.text))),
            Element::RichTextBlock(runs) => push(
                lines,
                expand_functions(&runs.iter().map(|run| run.text.as_str()).collect::<String>()),
            ),
            Element::FactSet(facts) => {
                for fact in facts {
                    let value = markdown::to_plain(&expand_functions(&fact.value));
                    push(lines, format!("{} {}", fact.title.trim(), value.trim()));
                }
            }
            Element::Container(container) => nodes_text(&container.items, lines),
            Element::ColumnSet(set) => {
                // A row of columns reads as one line
                let mut parts = Vec::new();
                for column in set.columns.iter().filter(|column| column.common.shows_at(WidthClass::Standard)) {
                    let mut column_lines = Vec::new();
                    nodes_text(&column.container.items, &mut column_lines);
                    parts.extend(column_lines);
                }
                push(lines, parts.join(" "));
            }
            Element::Table(table) => {
                for row in &table.rows {
                    let mut cells = Vec::new();
                    for cell in &row.cells {
                        let mut cell_lines = Vec::new();
                        nodes_text(&cell.items, &mut cell_lines);
                        cells.push(cell_lines.join(" "));
                    }
                    push(lines, cells.join(" | "));
                }
            }
            Element::Unknown { fallback: Some(fallback), .. } => {
                nodes_text(std::slice::from_ref(fallback.as_ref()), lines)
            }
            Element::Image(_) | Element::ImageSet { .. } | Element::ActionSet(_) | Element::Unknown { .. } => {}
        }
    }
}

fn push(lines: &mut Vec<String>, line: String) {
    let line = line.trim();
    if !line.is_empty() {
        lines.push(line.to_string());
    }
}

static FUNCTION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\{\{(DATE|TIME)\(\s*([^,)\s]+)\s*(?:,\s*(SHORT|LONG|COMPACT)\s*)?\)\}\}").unwrap()
});

// Card text can hold {{DATE(2026-01-15T09:30:00Z, SHORT)}} and {{TIME(…)}}, which the host
// shows in the reader's time zone. A timestamp we can't read is left as written.
pub fn expand_functions(text: &str) -> String {
    if !text.contains("{{") {
        return text.to_string();
    }
    FUNCTION
        .replace_all(text, |captures: &regex::Captures| {
            let Ok(time) = DateTime::parse_from_rfc3339(&captures[2]) else {
                return captures[0].to_string();
            };
            let time = time.with_timezone(&Local);
            let format = match (&captures[1], captures.get(3).map(|format| format.as_str())) {
                ("TIME", _) => "%H:%M",
                (_, Some("LONG")) => "%A, %B %-d, %Y",
                (_, Some("SHORT")) => "%a, %b %-d, %Y",
                _ => "%Y-%m-%d",
            };
            time.format(format).to_string()
        })
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::adaptive::parse_card;
    use serde_json::json;

    #[test]
    fn fallback_chain() {
        let with_fallback = parse_card(&json!({"fallbackText": "Fallback", "body": [{"type": "TextBlock", "text": "Body"}]}));
        let body_only = parse_card(&json!({"body": [{"type": "TextBlock", "text": "**Body** [link](https://x)"}]}));
        let empty = parse_card(&json!({"body": [{"type": "Image", "url": "https://x"}]}));

        assert_eq!(plain_text(Some("Summary"), &[with_fallback.clone()]), "Summary");
        assert_eq!(plain_text(Some("  "), &[with_fallback]), "Fallback");
        assert_eq!(plain_text(None, &[body_only]), "Body link");
        assert_eq!(plain_text(None, &[empty]), "Card");
        assert_eq!(plain_text(None, &[]), "Card");
    }

    #[test]
    fn hidden_and_narrow_only_text_is_left_out() {
        let card = parse_card(&json!({"body": [
            {"type": "TextBlock", "text": "shown"},
            {"type": "TextBlock", "text": "hidden", "isVisible": false},
            {"type": "TextBlock", "text": "narrow", "targetWidth": "atMost:veryNarrow"}
        ]}));
        assert_eq!(card_text(&card), "shown");
    }

    #[test]
    fn facts_and_columns() {
        let card = parse_card(&json!({"body": [
            {"type": "ColumnSet", "columns": [
                {"type": "Column", "items": [{"type": "TextBlock", "text": "+10"}]},
                {"type": "Column", "items": [{"type": "TextBlock", "text": "-2"}]}
            ]},
            {"type": "FactSet", "facts": [{"title": "Service:", "value": "[Ops](https://x)"}]}
        ]}));
        assert_eq!(card_text(&card), "+10 -2\nService: Ops");
    }

    #[test]
    fn date_and_time_functions() {
        let time = DateTime::parse_from_rfc3339("2026-01-15T09:30:00Z").unwrap().with_timezone(&Local);
        assert_eq!(
            expand_functions("at {{DATE(2026-01-15T09:30:00Z,SHORT)}} {{TIME(2026-01-15T09:30:00Z)}}"),
            format!("at {} {}", time.format("%a, %b %-d, %Y"), time.format("%H:%M"))
        );
        assert_eq!(expand_functions("{{DATE(nope)}}"), "{{DATE(nope)}}");
        assert_eq!(expand_functions("{{name}}"), "{{name}}");
    }
}
